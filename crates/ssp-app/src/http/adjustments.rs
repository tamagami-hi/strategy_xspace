use crate::admin::percent;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::adjustments::{self, AdjustmentRow, NewAdjustment};
use crate::db::admin_rows::RowError;
use crate::db::caller::{self, Caller};
use crate::db::{runs, trials};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use crate::jobs::builder::run_folder;
use crate::jobs::market_read::{ATTRIBUTION, MARGIN, reads_quotes};
use crate::jobs::{analysis, hold};
use aws_lc_rs::digest::{SHA256, digest};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::backtest::record::ANALYSIS_DIR;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::settings::{Settings, SpecialSessions};
use ssp_core::results::view::VIEW_DIR;
use std::path::PathBuf;
use uuid::Uuid;

mod compute;
use compute::{computed, context_of};

#[derive(Debug, Deserialize)]
pub struct AdjustmentBody {
    pub settings: Value,
    #[serde(default)]
    pub special_sessions: SpecialSessions,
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

fn hash_of(canonical: &Value, special_sessions: SpecialSessions) -> Vec<u8> {
    let text = match special_sessions {
        SpecialSessions::Include => canonical.to_string(),
        SpecialSessions::LeaveOut => format!("{canonical}\nspecial_sessions=leave_out"),
    };
    digest(&SHA256, text.as_bytes()).as_ref().to_vec()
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
        "special_sessions": row.special_sessions,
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
    let settings = Settings {
        special_sessions: body.special_sessions,
        ..settings_of(&body.settings)?
    };
    let canonical = serde_json::to_value(&settings).map_err(ApiError::internal)?;
    let hash = hash_of(&canonical, settings.special_sessions);
    let now = state.clock.now();
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let starts = hold.starts_after().map(unix_ms);
    if let Some(row) = adjustments::by_hash(pool, id, &hash).await? {
        let answer = answered(pool, id, row, starts).await?;
        return Ok((StatusCode::OK, Json(answer)));
    }
    let data = state.app_data.as_ref().ok_or_else(|| {
        ApiError::unconfigured("SSP_APP_DATA_DIR is unset, so no results are kept")
    })?;
    let folder: PathBuf = run_folder(data, run.owner_id, id);
    let context = context_of(pool, id, &folder).await?;
    let mut transaction = pool.begin().await?;
    crate::db::settings::lock(&mut transaction).await?;
    if let Some(row) = adjustments::by_hash(&mut *transaction, id, &hash).await? {
        transaction.commit().await?;
        let answer = answered(pool, id, row, starts).await?;
        return Ok((StatusCode::OK, Json(answer)));
    }
    let now = crate::http::limits::admission::admit(&mut transaction, &state, &signed).await?;
    let adjustment = Uuid::now_v7();
    let (inside, asked) = (folder.clone(), settings.clone());
    let written =
        tokio::task::spawn_blocking(move || computed(&inside, &context, &asked, adjustment))
            .await
            .map_err(ApiError::internal)?
            .map_err(ApiError::internal)?;
    let metrics = serde_json::to_value(&written.adjusted.metrics).map_err(ApiError::internal)?;
    let relative = format!(
        "users/{}/runs/{id}/{ANALYSIS_DIR}/{adjustment}",
        run.owner_id
    );
    let daily = format!("{relative}/{VIEW_DIR}/{DAILY_FILE}");
    let source = trials::FROM_ADJUSTMENT;
    let trial = trials::record(&mut transaction, id, source, Some(adjustment), &daily, now).await?;
    let row = NewAdjustment {
        id: adjustment,
        run: id,
        owner: caller.id,
        settings: &canonical,
        special_sessions: settings.special_sessions.name(),
        hash: &hash,
        trial,
        metrics: &metrics,
    };
    match adjustments::insert(&mut transaction, &row, now).await {
        Ok(()) => {}
        Err(RowError::Taken) => {
            drop(transaction);
            drop(written);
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
    if reads_quotes(&run.data_mode) {
        analysis::queue_read(
            &mut transaction,
            ATTRIBUTION,
            id,
            Some(adjustment),
            &relative,
            now,
        )
        .await?;
    }
    if state.span_dir.is_some() {
        analysis::queue_read(
            &mut transaction,
            MARGIN,
            id,
            Some(adjustment),
            &relative,
            now,
        )
        .await?;
    }
    adjustments::set_analysis(&mut transaction, adjustment, analysis_id).await?;
    runs::make_current(&mut transaction, id, adjustment).await?;
    if !runs::add_results_bytes(&mut transaction, &caller, id, written.bytes).await? {
        return Err(ApiError::not_found());
    }
    let family = trials::family_count(&mut transaction, id).await?;
    written.folder.commit(transaction).await?;
    let mut shown = metrics;
    shown["family_trials"] = json!(family);
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "adjustment_id": adjustment,
            "settings": canonical,
            "special_sessions": settings.special_sessions.name(),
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
                "special_sessions": row.special_sessions,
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
