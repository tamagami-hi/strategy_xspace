use crate::admin::percent;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::adjustments::{self, AdjustmentRow, NewAdjustment};
use crate::db::admin_rows::RowError;
use crate::db::caller::{self, Caller};
use crate::db::{runs, tables, trials};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use crate::jobs::builder::run_folder;
use crate::jobs::{analysis, hold};
use aws_lc_rs::digest::{SHA256, digest};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::adjust::view::{Adjusted, Run, Stored, adjust};
use ssp_core::backtest::record::{ANALYSIS_DIR, RUN_FILE, RunRecord};
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::charges::Tables;
use ssp_core::exchange::Exchange;
use ssp_core::metrics::report::{METRICS_FILE, Metrics, UNVERIFIED_RATES};
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::settings::Settings;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::{VIEW_DIR, VIEW_FILE};
use ssp_core::tables::{BrokeragePlanRow, ChargeRow, InstrumentKind};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct AdjustmentBody {
    pub settings: Value,
}

struct Context {
    record: RunRecord,
    charges: Vec<ChargeRow>,
    plan: Option<(String, Vec<BrokeragePlanRow>)>,
    unverified: bool,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the settings are refused", vec![detail(path, problem)])
}

fn normalised(mut settings: Settings) -> Settings {
    if let Some(dte) = &mut settings.dte {
        dte.sort_unstable();
        dte.dedup();
    }
    if let Some(days) = &mut settings.weekdays {
        days.sort_unstable();
        days.dedup();
    }
    if let Some(dates) = &mut settings.excluded_dates {
        dates.sort_unstable();
        dates.dedup();
    }
    for labels in settings
        .regimes
        .iter_mut()
        .flat_map(|regimes| regimes.values_mut())
    {
        labels.sort_unstable();
        labels.dedup();
    }
    settings
}

fn settings_of(asked: &Value) -> Result<Settings, ApiError> {
    let Some(given) = asked.as_object() else {
        return Err(refused(
            "settings",
            "an object of the adjustment's settings",
        ));
    };
    let mut given = given.clone();
    if let Some(percentage) = given.remove("slippage_pct") {
        if given.contains_key("slippage_pct_ppb") {
            let problem = "send slippage_pct or slippage_pct_ppb, not both";
            return Err(refused("slippage_pct", problem));
        }
        let text = percentage
            .as_str()
            .ok_or_else(|| refused("slippage_pct", "a decimal string, e.g. \"0.5\""))?;
        let ppb =
            percent::ppb(text).map_err(|error| refused("slippage_pct", &error.to_string()))?;
        given.insert("slippage_pct_ppb".to_string(), json!(ppb));
    }
    let settings: Settings = serde_json::from_value(Value::Object(given))
        .map_err(|error| refused("settings", &error.to_string()))?;
    if settings.slippage_pct_ppb.is_some_and(|ppb| ppb < 0) {
        return Err(refused("slippage_pct_ppb", "0 or more"));
    }
    Ok(normalised(settings))
}

async fn context_of(pool: &PgPool, folder: &Path) -> Result<Context, ApiError> {
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).map_err(ApiError::internal)?;
    let base: Metrics = read_json(&folder.join(METRICS_FILE)).map_err(ApiError::internal)?;
    let used = &record.rows;
    let charges = tables::charges(pool)
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        .filter(|row| used.charges.contains(&row.id))
        .collect();
    let plan = match &record.brokerage_plan {
        None => None,
        Some(name) => {
            let rows = tables::plan_rows(pool, name)
                .await
                .map_err(ApiError::internal)?
                .into_iter()
                .filter(|row| used.brokerage.contains(&row.id))
                .collect();
            Some((name.clone(), rows))
        }
    };
    let unverified = base.labels.iter().any(|label| label == UNVERIFIED_RATES);
    Ok(Context {
        record,
        charges,
        plan,
        unverified,
    })
}

fn computed(
    folder: &Path,
    context: &Context,
    settings: &Settings,
    id: Uuid,
) -> Result<Adjusted, String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).map_err(|e| text(&e))?;
    let trades: Vec<Trade> = read_table(&folder.join(TRADES_FILE)).map_err(|e| text(&e))?;
    let days: Vec<DailyRow> = read_table(&folder.join(DAILY_FILE)).map_err(|e| text(&e))?;
    let record = &context.record;
    let exchange = Exchange::from_name(&record.exchange)
        .ok_or_else(|| format!("the run's exchange {} is not known", record.exchange))?;
    let plan = context
        .plan
        .as_ref()
        .map(|(name, rows)| Plan { name, rows });
    let run = Run {
        exchange,
        kind: InstrumentKind::IndexOption,
        tables: Tables {
            charges: &context.charges,
            plan,
        },
        unverified_rates: context.unverified,
        capital_paise: record.capital_paise,
        risk_free_rates: Vec::new(),
        strategy: record.strategy.clone(),
    };
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
    };
    let adjusted = adjust(&stored, settings, &run);
    let partial =
        PartialFolder::create(&folder.join(ANALYSIS_DIR), &id.to_string()).map_err(|e| text(&e))?;
    let view = partial.path().join(VIEW_DIR);
    fs::create_dir_all(&view).map_err(|e| text(&e))?;
    write_json(&view.join(VIEW_FILE), &adjusted.record).map_err(|e| text(&e))?;
    write_table(&view.join(DAILY_FILE), &adjusted.days).map_err(|e| text(&e))?;
    write_table(&view.join(TRADES_FILE), &adjusted.trades).map_err(|e| text(&e))?;
    partial.finish().map_err(|e| text(&e))?;
    Ok(adjusted)
}

async fn answered(
    pool: &PgPool,
    run: Uuid,
    row: AdjustmentRow,
    starts: Option<i64>,
) -> Result<Value, ApiError> {
    let mut connection = pool.acquire().await?;
    runs::make_current(&mut connection, run, row.id).await?;
    let family = trials::family_count(&mut connection, run).await?;
    let mut metrics = row.metrics.0;
    metrics["family_trials"] = json!(family);
    Ok(json!({
        "adjustment_id": row.id,
        "settings": row.settings.0,
        "metrics": metrics,
        "trial_recorded": false,
        "analysis_id": row.analysis_id,
        "analysis_starts_after_ts": starts,
    }))
}

pub async fn apply(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<AdjustmentBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    if !caller::owns_run(pool, &caller, id).await? {
        return Err(ApiError::not_found());
    }
    let run = runs::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if run.status != "done" {
        let status = &run.status;
        let message = format!("a run is adjusted once it is done; it is {status}");
        return Err(ApiError::conflict(message));
    }
    let settings = settings_of(&body.settings)?;
    let canonical = serde_json::to_value(&settings).map_err(ApiError::internal)?;
    let hash = digest(&SHA256, canonical.to_string().as_bytes())
        .as_ref()
        .to_vec();
    let now = state.clock.now();
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let starts = hold.held_until.filter(|_| hold.holds_work()).map(unix_ms);
    if let Some(row) = adjustments::by_hash(pool, id, &hash).await? {
        let answer = answered(pool, id, row, starts).await?;
        return Ok((StatusCode::OK, Json(answer)));
    }
    let data = state.app_data.as_ref().ok_or_else(|| {
        ApiError::unconfigured("SSP_APP_DATA_DIR is unset, so no results are kept")
    })?;
    let folder: PathBuf = run_folder(data, run.owner_id, id);
    let context = context_of(pool, &folder).await?;
    let adjustment = Uuid::now_v7();
    let (inside, asked) = (folder.clone(), settings.clone());
    let adjusted =
        tokio::task::spawn_blocking(move || computed(&inside, &context, &asked, adjustment))
            .await
            .map_err(ApiError::internal)?
            .map_err(ApiError::internal)?;
    let metrics = serde_json::to_value(&adjusted.metrics).map_err(ApiError::internal)?;
    let relative = format!(
        "users/{}/runs/{id}/{ANALYSIS_DIR}/{adjustment}",
        run.owner_id
    );
    let daily = format!("{relative}/{VIEW_DIR}/{DAILY_FILE}");
    let mut transaction = pool.begin().await?;
    let source = trials::FROM_ADJUSTMENT;
    let trial = trials::record(&mut transaction, id, source, Some(adjustment), &daily, now).await?;
    let row = NewAdjustment {
        id: adjustment,
        run: id,
        owner: caller.id,
        settings: &canonical,
        hash: &hash,
        trial,
        metrics: &metrics,
    };
    match adjustments::insert(&mut transaction, &row, now).await {
        Ok(()) => {}
        Err(RowError::Taken) => {
            drop(transaction);
            let written = folder.join(ANALYSIS_DIR).join(adjustment.to_string());
            if let Err(error) = fs::remove_dir_all(&written) {
                tracing::warn!("adjustments: the view of a repeated setting stayed: {error}");
            }
            let row = adjustments::by_hash(pool, id, &hash)
                .await?
                .ok_or_else(ApiError::not_found)?;
            let answer = answered(pool, id, row, starts).await?;
            return Ok((StatusCode::OK, Json(answer)));
        }
        Err(RowError::Database(error)) => return Err(error.into()),
    }
    let (analysis_id, _) =
        analysis::queue_full(&mut transaction, id, Some(adjustment), &relative, now)
            .await?
            .ok_or_else(ApiError::not_found)?;
    adjustments::set_analysis(&mut transaction, adjustment, analysis_id).await?;
    runs::make_current(&mut transaction, id, adjustment).await?;
    let family = trials::family_count(&mut transaction, id).await?;
    transaction.commit().await?;
    let mut shown = metrics;
    shown["family_trials"] = json!(family);
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "adjustment_id": adjustment,
            "settings": canonical,
            "metrics": shown,
            "trial_recorded": true,
            "analysis_id": analysis_id,
            "analysis_starts_after_ts": starts,
        })),
    ))
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    caller::run(pool, &caller, id, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    let run = runs::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let items: Vec<Value> = adjustments::list(pool, id)
        .await?
        .into_iter()
        .map(|row| {
            json!({
                "adjustment_id": row.id,
                "settings": row.settings.0,
                "created_ts": unix_ms(row.created_at),
                "created_by": row.created_by_username,
                "metrics": row.metrics.0,
                "analysis_status": row.analysis_status,
            })
        })
        .collect();
    Ok(Json(json!({
        "current_adjustment_id": run.current_adjustment_id,
        "items": items,
    })))
}
