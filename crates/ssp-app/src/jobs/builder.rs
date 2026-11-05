use crate::catalogue::Catalogues;
use crate::clock::Clock;
use crate::db::runs::{self, RunRow};
use crate::db::{strategies, tables, trials};
use crate::jobs::analysis;
use crate::jobs::charged::{self, BROKERAGE_ROWS, CHARGE_ROWS, LOT_SIZE_ROWS};
use crate::jobs::market;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::storage;
use crate::jobs::transcode::LIMIT_BYTES;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::backtest::input::{AdminRows, FillModel, Progress, RunFields};
use ssp_core::backtest::matrix;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::backtest::{self, Accepted, Extras, RunInput, RunSummary};
use ssp_core::catalogue::build::Query;
use ssp_core::costs::brokerage::Plan;
use ssp_core::metrics::report::UNVERIFIED_RATES;
use ssp_core::registry::market::MarketRow;
use ssp_core::registry::register::source_of;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::view::{StrategyVersion, VIEW_DIR};
use ssp_core::spec::document::{Document, Underlying as Named};
use ssp_core::spec::series::{BarTimeframe, DataMode};
use ssp_core::spec::validate::validate;
use ssp_core::store::day_source::StoreAccess;
use ssp_core::tables::{BrokeragePlanRow, ChargeRow, LotSizeRow, RiskFreeRateRow, SessionRow};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::OffsetDateTime;
use tokio::sync::watch;
use uuid::Uuid;

pub const AWAITING_REGISTRATION: &str = "awaiting_registration";

pub struct Builder {
    pub pool: PgPool,
    pub archive: PathBuf,
    pub app_data: PathBuf,
    pub cache: Option<PathBuf>,
    pub catalogues: Arc<Catalogues>,
    pub clock: Arc<dyn Clock>,
}

pub enum RunEnd<'a> {
    Done(Option<&'a Value>),
    Failed(&'a str),
    Cancelled,
    Queued,
}

pub fn run_folder(data: &Path, owner: Uuid, run: Uuid) -> PathBuf {
    runs_folder(data, owner).join(run.to_string())
}

pub(crate) fn runs_folder(data: &Path, owner: Uuid) -> PathBuf {
    data.join("users").join(owner.to_string()).join("runs")
}

pub(crate) fn relative(owner: Uuid, run: Uuid) -> String {
    format!("users/{owner}/runs/{run}")
}

pub const DTE_FILTER_NOT_APPLIED: &str = "dte_filter_not_applied";

pub fn accepted_of(target: &Value) -> Accepted {
    Accepted {
        dte_filter_not_applied: target[DTE_FILTER_NOT_APPLIED] == true,
    }
}

pub fn run_of(row: &JobRow) -> Option<Uuid> {
    if row.kind != Kind::BuilderRun.name() {
        return None;
    }
    row.target.0.get("run_id")?.as_str()?.parse().ok()
}

pub(crate) fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub(crate) fn fields_of(run: &RunRow) -> Result<RunFields, String> {
    let named = |what: &str, value: &str| format!("the run's {what} {value} is not known");
    let timeframe = match run.bar_timeframe.as_deref() {
        None => None,
        Some(name) => Some(BarTimeframe::from_name(name).ok_or(named("bar_timeframe", name))?),
    };
    Ok(RunFields {
        date_from: run.date_from,
        date_to: run.date_to,
        data_mode: DataMode::from_name(&run.data_mode).ok_or(named("data_mode", &run.data_mode))?,
        bar_timeframe: timeframe,
        fill_model: FillModel::from_name(&run.fill_model)
            .ok_or(named("fill_model", &run.fill_model))?,
        capital_paise: run.capital_paise,
        benchmark_sharpe: run.benchmark_sharpe,
        include_untrusted_days: run.include_untrusted_days,
    })
}

struct Charged {
    charges: Vec<ChargeRow>,
    brokerage: Vec<BrokeragePlanRow>,
    lot_sizes: Vec<LotSizeRow>,
}

pub(crate) struct Tables {
    pub(crate) sessions: Vec<SessionRow>,
    pub(crate) lot_sizes: Vec<LotSizeRow>,
    pub(crate) charges: Vec<ChargeRow>,
    pub(crate) plan: Option<(String, Vec<BrokeragePlanRow>)>,
    pub(crate) risk_free_rates: Vec<RiskFreeRateRow>,
    pub(crate) market_rows: Vec<MarketRow>,
}

fn summary_of(
    summary: &RunSummary,
    folder: &str,
    bytes: Option<u64>,
    charged: &Charged,
) -> Result<Value, String> {
    let unverified = summary
        .metrics
        .labels
        .iter()
        .any(|label| label == UNVERIFIED_RATES);
    let used = &summary.rows;
    Ok(json!({
        "folder": folder,
        "days_total": summary.days_total,
        "days_traded": summary.days_traded,
        "left_out": serde_json::to_value(&summary.left_out).map_err(text)?,
        "metrics": serde_json::to_value(&summary.metrics).map_err(text)?,
        "rows": serde_json::to_value(used).map_err(text)?,
        CHARGE_ROWS: charged::charges_used(&charged.charges, &used.charges)?,
        BROKERAGE_ROWS: charged::brokerage_used(&charged.brokerage, &used.brokerage)?,
        LOT_SIZE_ROWS: charged::lots_used(&charged.lot_sizes, &used.lot_sizes)?,
        "unknown_charges": summary.unknown_charges,
        "cost_rows_unverified": unverified,
        "results_bytes": bytes,
    }))
}

pub fn handler(builder: Arc<Builder>) -> Handler {
    Arc::new(move |job| {
        let builder = builder.clone();
        Box::pin(async move { builder.attempt(job).await.unwrap_or_else(Outcome::Failed) })
    })
}

impl Builder {
    pub(crate) fn store_of(&self, fields: &RunFields) -> Option<StoreAccess> {
        self.cache.as_ref().map(|cache| StoreAccess {
            cache: cache.clone(),
            limit: LIMIT_BYTES,
            allow_untrusted: fields.include_untrusted_days,
        })
    }

    pub(crate) async fn tables(&self, run: &RunRow, document: &Document) -> Result<Tables, String> {
        let pool = &self.pool;
        let underlying = Underlying::from_name(matrix::name(document));
        let market_rows = underlying.map_or_else(Vec::new, |underlying| {
            market::market_rows(&self.app_data, underlying)
        });
        let plan = match run.brokerage_plan_id {
            None => None,
            Some(plan) => Some(
                tables::brokerage_plan(pool, plan)
                    .await
                    .map_err(text)?
                    .ok_or("the run's brokerage plan is gone")?,
            ),
        };
        Ok(Tables {
            sessions: tables::sessions(pool).await.map_err(text)?,
            lot_sizes: tables::lot_sizes(pool).await.map_err(text)?,
            charges: tables::charges(pool).await.map_err(text)?,
            plan,
            risk_free_rates: tables::risk_free_rates(pool).await.map_err(text)?,
            market_rows,
        })
    }

    pub(crate) async fn awaiting(
        &self,
        job: &JobRow,
        document: &Document,
        fields: &RunFields,
    ) -> Result<bool, String> {
        let Named::Index { name } = &document.underlying else {
            return Ok(false);
        };
        let Some(underlying) = Underlying::from_name(name) else {
            return Ok(false);
        };
        let registry = self.catalogues.registry().unwrap_or_default();
        let listing = list_chain_days(&self.archive, Some(underlying)).map_err(text)?;
        let source = source_of(underlying);
        let pending = listing.days.iter().any(|day| {
            (fields.date_from..=fields.date_to).contains(&day.date)
                && !registry.is_registered(day.date, &source)
        });
        if !pending {
            return Ok(false);
        }
        let last = queue::last_finished(&self.pool, Kind::RegistryCheck)
            .await
            .map_err(text)?;
        if last.is_some_and(|last| last >= job.created_at) {
            return Ok(false);
        }
        if !queue::has_pending(&self.pool, Kind::RegistryCheck)
            .await
            .map_err(text)?
        {
            let mut connection = self.pool.acquire().await.map_err(text)?;
            let target = json!({ "for_run": run_of(job) });
            let now = self.clock.now();
            queue::enqueue(&mut connection, None, Kind::RegistryCheck, &target, now)
                .await
                .map_err(text)?;
        }
        Ok(true)
    }

    async fn attempt(&self, job: JobRow) -> Result<Outcome, String> {
        let id = run_of(&job).ok_or("the job names no run")?;
        let pool = &self.pool;
        let run = runs::by_id(pool, id)
            .await
            .map_err(text)?
            .ok_or("the run is gone")?;
        let version = strategies::version(pool, run.strategy_id, run.strategy_version)
            .await
            .map_err(text)?
            .ok_or("the strategy version is gone")?;
        let document = validate(&version.spec.0.to_string())
            .document
            .ok_or("the saved strategy version no longer validates")?;
        let fields = fields_of(&run)?;
        if self.awaiting(&job, &document, &fields).await? {
            return Ok(Outcome::Requeue(AWAITING_REGISTRATION.to_string()));
        }
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: fields.include_untrusted_days,
        };
        let catalogue = self
            .catalogues
            .answer(&query)
            .ok_or("the catalogue is not built")?;
        let registry = self
            .catalogues
            .registry()
            .ok_or("the registry is not read")?;
        let Tables {
            sessions,
            lot_sizes,
            charges,
            plan,
            risk_free_rates,
            market_rows,
        } = self.tables(&run, &document).await?;
        let store = self.store_of(&fields);
        let parent = runs_folder(&self.app_data, run.owner_id);
        let leftover = parent.join(format!(".{id}.partial"));
        if leftover.exists() {
            fs::remove_dir_all(&leftover).map_err(text)?;
        }
        let partial = PartialFolder::create(&parent, &id.to_string()).map_err(text)?;
        let charged = Charged {
            charges: charges.clone(),
            brokerage: plan
                .as_ref()
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default(),
            lot_sizes: lot_sizes.clone(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let (progress, mut reported) = watch::channel(None::<Progress>);
        let archive = self.archive.clone();
        let accepted = accepted_of(&job.target.0);
        let strategy = StrategyVersion {
            strategy_id: run.strategy_id.to_string(),
            version: run.strategy_version as u32,
        };
        let mut task = tokio::task::spawn_blocking(move || {
            let brokerage = plan.as_ref().map(|(name, rows)| Plan { name, rows });
            let input = RunInput {
                document: &document,
                strategy: &strategy,
                fields,
                brokerage,
                archive: &archive,
                registry: &registry,
                tables: AdminRows {
                    sessions: &sessions,
                    lot_sizes: &lot_sizes,
                    charges: &charges,
                },
                catalogue: &catalogue,
                folder: partial.path(),
                store: store.as_ref(),
            };
            let mut report = |step: &Progress| {
                progress.send_replace(Some(*step));
            };
            let extras = Extras {
                accepted,
                risk_free_rates: &risk_free_rates,
                market_rows: &market_rows,
                ..Extras::default()
            };
            match backtest::run_with(&input, &extras, &mut report, &stop) {
                Ok(summary) => partial
                    .finish()
                    .map(|folder| (summary, folder))
                    .map_err(text),
                Err(error) => {
                    if let Err(removed) = fs::remove_dir_all(partial.path()) {
                        tracing::warn!("builder_run: the partial folder stayed: {removed}");
                    }
                    Err(error.to_string())
                }
            }
        });
        let mut listening = true;
        let ran = loop {
            tokio::select! {
                ended = &mut task => break ended.map_err(text)?,
                changed = reported.changed(), if listening => {
                    if changed.is_err() {
                        listening = false;
                        continue;
                    }
                    let step = *reported.borrow_and_update();
                    if let Some(step) = step {
                        self.report(&job, id, &step).await;
                    }
                }
            }
        };
        let (summary, folder) = ran?;
        let relative = relative(run.owner_id, id);
        let bytes = storage::bytes_under(&folder)
            .inspect_err(|error| tracing::warn!("builder_run: {id} not measured: {error}"))
            .ok();
        let done = summary_of(&summary, &relative, bytes, &charged)?;
        Ok(Outcome::Done(Some(done)))
    }

    async fn report(&self, job: &JobRow, run: Uuid, step: &Progress) {
        let progress = json!({
            "days_done": step.days_done,
            "days_total": step.days_total,
            "pnl_paise": step.pnl_paise,
        });
        let reported = queue::set_progress(&self.pool, job.id, &progress).await;
        let mirrored = runs::set_progress(&self.pool, run, step.days_done, step.days_total).await;
        if let Err(error) = reported.and(mirrored) {
            tracing::warn!("builder_run: progress not written: {error}");
        }
    }
}

pub async fn mirror(
    connection: &mut PgConnection,
    run: Uuid,
    end: RunEnd<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    match end {
        RunEnd::Queued => runs::mark_queued(connection, run).await,
        RunEnd::Failed(error) => {
            runs::mark_ended(connection, run, "failed", Some(error), now).await
        }
        RunEnd::Cancelled => runs::mark_ended(connection, run, "cancelled", None, now).await,
        RunEnd::Done(summary) => {
            crate::db::settings::lock(connection).await?;
            let summary = summary.cloned().unwrap_or(Value::Null);
            runs::mark_done(connection, run, &summary, now).await?;
            let folder = summary["folder"].as_str().unwrap_or_default();
            let base = format!("{folder}/{ANALYSIS_DIR}/{BASE_VIEW}");
            let daily = format!("{base}/{VIEW_DIR}/{DAILY_FILE}");
            trials::record(connection, run, trials::FROM_RUN, None, &daily, now).await?;
            analysis::queue_full(connection, run, None, &base, now).await?;
            Ok(())
        }
    }
}
