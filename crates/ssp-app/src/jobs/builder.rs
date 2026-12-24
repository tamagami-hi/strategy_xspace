use crate::catalogue::Catalogues;
use crate::clock::Clock;
use crate::db::runs;
use crate::db::{source_days, strategies, trials};
use crate::http::chain_expiries::ChainExpiries;
use crate::jobs::analysis;
pub(crate) use crate::jobs::builder_tables::Tables;
use crate::jobs::builder_tables::summary_of;
use crate::jobs::builder_work::{OnArchive, Source, Work};
use crate::jobs::days_not_run;
pub(crate) use crate::jobs::fields::fields_of;
use crate::jobs::lot_refresh::KEPT_FOLDER;
use crate::jobs::market_read::{ATTRIBUTION, MARGIN};
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::storage;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::backtest::Accepted;
use ssp_core::backtest::input::{Progress, RunFields, RunSummary};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::catalogue::build::Query;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::view::{StrategyVersion, VIEW_DIR};
use ssp_core::spec::series::DataMode;
use ssp_core::spec::validate::validate;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::OffsetDateTime;
use tokio::sync::watch;
use uuid::Uuid;

pub const AWAITING_SCAN: &str = "awaiting_scan";

pub struct Builder {
    pub pool: PgPool,
    pub archive: PathBuf,
    pub app_data: PathBuf,
    pub cache: Option<PathBuf>,
    pub candles: Option<PathBuf>,
    pub catalogues: Arc<Catalogues>,
    pub clock: Arc<dyn Clock>,
    pub chain_expiries: Arc<ChainExpiries>,
}

pub enum RunEnd<'a> {
    Done {
        summary: Option<&'a Value>,
        margin: bool,
    },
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

pub fn handler(builder: Arc<Builder>) -> Handler {
    Arc::new(move |job| {
        let builder = builder.clone();
        Box::pin(async move { builder.attempt(job).await.unwrap_or_else(Outcome::Failed) })
    })
}

impl Builder {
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
        let on_candles = self.on_candles(&run, &fields)?;
        if on_candles.is_none() && self.awaiting(&job, &document, &fields).await? {
            return Ok(Outcome::Requeue(AWAITING_SCAN.to_string()));
        }
        let source = match (on_candles, fields.data_mode) {
            (Some(source), _) => source,
            (None, DataMode::Hybrid) => self.hybrid(&run, self.on_archive(&fields)?)?,
            (None, _) => Source::Archive(Box::new(self.on_archive(&fields)?)),
        };
        let tables = self.tables(&run, &document).await?;
        let charged = tables.charged();
        let parent = runs_folder(&self.app_data, run.owner_id);
        let partial = PartialFolder::replace(&parent, &id.to_string()).map_err(text)?;
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let (progress, mut reported) = watch::channel(None::<Progress>);
        let work = Work {
            document,
            strategy: StrategyVersion {
                strategy_id: run.strategy_id.to_string(),
                version: run.strategy_version as u32,
            },
            fields,
            tables,
            source,
            archive: self.archive.clone(),
            candle_files: self.candles.clone(),
            accepted: accepted_of(&job.target.0),
            folder: partial.path().to_path_buf(),
            dhan: self.app_data.join(KEPT_FOLDER),
            expiries: self.chain_expiries.clone(),
        };
        let mut task = tokio::task::spawn_blocking(move || {
            let mut report = |step: &Progress| {
                progress.send_replace(Some(*step));
            };
            let left = work.days_not_run();
            days_not_run::keep(partial.path(), &left)?;
            storage::run_into(partial, || work.run(&mut report, &stop))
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
        log_archive_days("run", id, &summary);
        let relative = relative(run.owner_id, id);
        let bytes = storage::bytes_under(&folder)
            .inspect_err(|error| tracing::warn!("builder_run: {id} not measured: {error}"))
            .ok();
        source_days::put_refused_candles(&self.pool, &summary.refused_candles)
            .await
            .map_err(text)?;
        let done = summary_of(&summary, &relative, bytes, &charged)?;
        Ok(Outcome::Done(Some(done)))
    }

    pub(crate) fn on_archive(&self, fields: &RunFields) -> Result<OnArchive, String> {
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: fields.include_untrusted_days,
        };
        Ok(OnArchive {
            catalogue: self
                .catalogues
                .answer(&query)
                .ok_or("the catalogue is not built")?,
            store: self.store_of(fields),
        })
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
        RunEnd::Done { summary, margin } => {
            crate::db::settings::lock(connection).await?;
            let summary = summary.cloned().unwrap_or(Value::Null);
            runs::mark_done(connection, run, &summary, now).await?;
            let folder = summary["folder"].as_str().unwrap_or_default();
            let base = format!("{folder}/{ANALYSIS_DIR}/{BASE_VIEW}");
            let daily = format!("{base}/{VIEW_DIR}/{DAILY_FILE}");
            trials::record(connection, run, trials::FROM_RUN, None, &daily, now).await?;
            analysis::queue_full(connection, run, &base, now).await?;
            analysis::queue_read(connection, ATTRIBUTION, run, None, &base, now).await?;
            if margin {
                analysis::queue_read(connection, MARGIN, run, None, &base, now).await?;
            }
            Ok(())
        }
    }
}

pub(crate) fn log_archive_days(what: &str, id: Uuid, summary: &RunSummary) {
    if let Some(read) = summary.archive_days.filter(|read| *read > 0) {
        tracing::info!(
            "{what} {id}: {read} of {} per-second days read from the archive; the replay store held none of them",
            summary.days_total
        );
    }
}
