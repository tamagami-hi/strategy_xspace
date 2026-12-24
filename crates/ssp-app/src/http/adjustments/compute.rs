use crate::db::sweeps;
use crate::http::error::ApiError;
use crate::jobs::sweep_files::CHARGED_FILE;
use crate::jobs::{charged, queue};
use crate::uncommitted::Uncommitted;
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use ssp_core::adjust::view::{Adjusted, Run, Stored, adjust_cycles};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE, RunRecord};
use ssp_core::backtest::splits::split_labels;
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::charges::Tables;
use ssp_core::costs::freeze::{FreezeRow, Freezes};
use ssp_core::exchange::Exchange;
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::report::{
    DTE_NOT_APPLIED, METRICS_FILE, OPTIMISTIC_FILLS, UNVERIFIED_RATES,
};
use ssp_core::results::ResultsError;
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::floors::SaleFloors;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::path::{PATH_FILE, Stretch};
use ssp_core::results::positions::POSITIONS_FILE;
use ssp_core::results::settings::Settings;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::{FILL_TICKS_FILE, FillTicks, RateUsed, VIEW_DIR, VIEW_FILE};
use ssp_core::tables::{BrokeragePlanRow, ChargeRow, InstrumentKind};
use std::fs;
use std::path::Path;
use uuid::Uuid;

const CARRIED: [&str; 2] = [OPTIMISTIC_FILLS, DTE_NOT_APPLIED];

pub(super) struct Context {
    record: RunRecord,
    rates: Vec<RateUsed>,
    charges: Vec<ChargeRow>,
    plan: Option<(String, Vec<BrokeragePlanRow>)>,
    freezes: Vec<FreezeRow>,
    unverified: bool,
    carried: Vec<String>,
    kind: InstrumentKind,
    intraday: bool,
    books: Books,
}

pub(super) struct Written {
    pub adjusted: Adjusted,
    pub bytes: i64,
    pub folder: Uncommitted,
}

async fn rows_of(
    connection: &mut PgConnection,
    run: Uuid,
    folder: &Path,
) -> Result<Value, ApiError> {
    if let Some(sweep) = sweeps::of_run(connection, run).await? {
        let user = folder.parent().and_then(Path::parent);
        let user = user.ok_or_else(|| ApiError::internal("a trial has no user folder"))?;
        let kept = user
            .join("sweeps")
            .join(sweep.to_string())
            .join(CHARGED_FILE);
        return read_json(&kept).map_err(ApiError::internal);
    }
    let job = queue::for_run(connection, run)
        .await?
        .ok_or_else(|| ApiError::internal("the run has no builder job"))?;
    Ok(job.progress.map(|progress| progress.0).unwrap_or_default())
}

pub(super) async fn context_of(
    connection: &mut PgConnection,
    run: Uuid,
    folder: &Path,
) -> Result<Context, ApiError> {
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).map_err(ApiError::internal)?;
    let base: StoredLabels = read_json(&folder.join(METRICS_FILE)).map_err(ApiError::internal)?;
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    let viewed: StoredRates = read_json(&view.join(VIEW_FILE)).map_err(ApiError::internal)?;
    let summary = rows_of(connection, run, folder).await?;
    let charges = charged::charges_of(&summary).map_err(ApiError::internal)?;
    let plan = match &record.brokerage_plan {
        None => None,
        Some(name) => {
            let rows = charged::brokerage_of(&summary).map_err(ApiError::internal)?;
            Some((name.clone(), rows))
        }
    };
    let freezes = charged::freezes_of(&summary).map_err(ApiError::internal)?;
    let unverified = base.labels.iter().any(|label| label == UNVERIFIED_RATES);
    let carries = |label: &&String| CARRIED.contains(&label.as_str());
    let carried: Vec<String> = base.labels.iter().filter(carries).cloned().collect();
    let kind = charged::run_kind(&record.document).map_err(ApiError::internal)?;
    let intraday = charged::is_intraday(&record.document).map_err(ApiError::internal)?;
    let books = charged::run_books(&record.document).map_err(ApiError::internal)?;
    Ok(Context {
        record,
        rates: viewed.risk_free_rates,
        charges,
        plan,
        freezes,
        unverified,
        carried,
        kind,
        intraday,
        books,
    })
}

#[derive(Deserialize)]
struct StoredLabels {
    #[serde(default)]
    labels: Vec<String>,
}

#[derive(Deserialize)]
struct StoredRates {
    risk_free_rates: Vec<RateUsed>,
}

fn stored_path(folder: &Path) -> Result<Vec<Stretch>, ResultsError> {
    let path = folder.join(PATH_FILE);
    if path.exists() {
        read_table(&path)
    } else {
        Ok(Vec::new())
    }
}

pub(super) fn computed(
    folder: &Path,
    context: &Context,
    settings: &Settings,
    id: Uuid,
) -> Result<Written, String> {
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).map_err(|e| text(&e))?;
    let trades: Vec<Trade> = read_table(&folder.join(TRADES_FILE)).map_err(|e| text(&e))?;
    let days: Vec<DailyRow> = read_table(&folder.join(DAILY_FILE)).map_err(|e| text(&e))?;
    let path = stored_path(folder).map_err(|e| text(&e))?;
    let floors = SaleFloors::read(folder).map_err(|e| text(&e))?;
    let record = &context.record;
    let exchange = Exchange::from_name(&record.exchange)
        .ok_or_else(|| format!("the run's exchange {} is not known", record.exchange))?;
    let freezes = Freezes::of(&record.underlying, &context.freezes);
    let plan = Plan::of(context.plan.as_ref(), freezes);
    let run = Run {
        exchange,
        kind: context.kind,
        tables: Tables {
            charges: &context.charges,
            plan,
        },
        unverified_rates: context.unverified,
        capital_paise: record.capital_paise,
        benchmark_sharpe: record.benchmark_sharpe,
        risk_free_rates: context.rates.clone(),
        strategy: record.strategy.clone(),
        intraday: context.intraday,
        books: context.books.clone(),
        special_days: record.special_days.iter().flatten().copied().collect(),
        floors,
        session_dte: record.session_dte.clone(),
    };
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &path,
    };
    let no_expiry = context.carried.iter().any(|label| label == DTE_NOT_APPLIED);
    let without_dte = Settings {
        dte: None,
        ..settings.clone()
    };
    let applied = if no_expiry { &without_dte } else { settings };
    let left_out = record.left_out_cycles.as_deref().unwrap_or_default();
    let mut adjusted = adjust_cycles(&stored, applied, &run, left_out);
    let splits = record.splits.as_deref().unwrap_or_default();
    let labels = split_labels(splits, &record.left_out, record.date_from);
    adjusted.metrics.labels.extend(labels);
    adjusted
        .metrics
        .labels
        .extend(context.carried.iter().cloned());
    let partial =
        PartialFolder::create(&folder.join(ANALYSIS_DIR), &id.to_string()).map_err(|e| text(&e))?;
    let mut written = Written {
        adjusted,
        bytes: 0,
        folder: Uncommitted::new(partial.path().to_path_buf()),
    };
    let view = partial.path().join(VIEW_DIR);
    fs::create_dir_all(&view).map_err(|e| text(&e))?;
    write_json(&view.join(VIEW_FILE), &written.adjusted.record).map_err(|e| text(&e))?;
    write_table(&view.join(DAILY_FILE), &written.adjusted.days).map_err(|e| text(&e))?;
    write_table(&view.join(TRADES_FILE), &written.adjusted.trades).map_err(|e| text(&e))?;
    write_table(&view.join(POSITIONS_FILE), &written.adjusted.positions).map_err(|e| text(&e))?;
    write_json(&view.join(METRICS_FILE), &written.adjusted.metrics).map_err(|e| text(&e))?;
    let ticks = FillTicks {
        ticks: written.adjusted.fill_ticks.clone(),
    };
    write_json(&view.join(FILL_TICKS_FILE), &ticks).map_err(|e| text(&e))?;
    for name in [
        VIEW_FILE,
        DAILY_FILE,
        TRADES_FILE,
        POSITIONS_FILE,
        METRICS_FILE,
        FILL_TICKS_FILE,
    ] {
        let bytes = fs::metadata(view.join(name)).map_err(|e| text(&e))?.len();
        let bytes = i64::try_from(bytes).map_err(|e| text(&e))?;
        written.bytes = written
            .bytes
            .checked_add(bytes)
            .ok_or("view size exceeds int64")?;
    }
    written
        .folder
        .moved_to(partial.finish().map_err(|e| text(&e))?);
    Ok(written)
}
