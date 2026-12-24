use crate::db::runs::{self, RunRow};
use crate::db::sweeps::{self, SweepRow};
use crate::db::{source_days, strategies, trials};
use crate::jobs::builder::{
    AWAITING_SCAN, Builder, Tables, accepted_of, fields_of, log_archive_days, relative,
    runs_folder, text,
};
use crate::jobs::days_not_run;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::storage;
use crate::jobs::sweep_files::{counted, finish_trial, keep_rows, report_of, write_summary};
use crate::jobs::sweep_plan::{Search, combinations, declared_values};
use crate::jobs::sweep_source::{Threads, Waved};
use crate::uncommitted::Uncommitted;
use serde_json::{Value, json};
use ssp_core::backtest::input::AdminRows;
use ssp_core::backtest::matrix::name;
use ssp_core::backtest::not_run::{Folders, days_not_run};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::backtest::trials::{Trial, TrialProgress};
use ssp_core::backtest::{Extras, RefusedCandle, RunInput, RunSummary};
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::view::{StrategyVersion, VIEW_DIR};
use ssp_core::spec::document::{Document, StrategyType};
use ssp_core::spec::series::DataMode;
use ssp_core::spec::validate::validate;
use ssp_core::spec::values::ParamValues;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

pub const WALK_FORWARD: &str = "walk_forward";
const FINISHED_HELD: usize = 64;

pub struct Sweeper {
    pub builder: Arc<Builder>,
}

pub(crate) struct Pending {
    pub(crate) id: Uuid,
    pub(crate) values: ParamValues,
}

pub(crate) struct Wave {
    pub(crate) pending: Vec<Pending>,
    pub(crate) embargo: Option<usize>,
}

struct Finished {
    id: Uuid,
    folder: Result<Uncommitted, String>,
    report: Result<Value, String>,
    refused: Vec<RefusedCandle>,
}

pub fn sweep_folder(data: &Path, owner: Uuid, sweep: Uuid) -> PathBuf {
    let user = data.join("users").join(owner.to_string());
    user.join("sweeps").join(sweep.to_string())
}

pub fn sweep_relative(owner: Uuid, sweep: Uuid) -> String {
    format!("users/{owner}/sweeps/{sweep}")
}

pub fn sweep_of(row: &JobRow) -> Option<Uuid> {
    let kinds = [Kind::Sweep.name(), Kind::WalkForward.name()];
    if !kinds.contains(&row.kind.as_str()) {
        return None;
    }
    row.target.0.get("sweep_id")?.as_str()?.parse().ok()
}

pub fn handler(sweeper: Arc<Sweeper>) -> Handler {
    Arc::new(move |job| {
        let sweeper = sweeper.clone();
        Box::pin(async move { sweeper.attempt(job).await.unwrap_or_else(Outcome::Failed) })
    })
}

fn cleared(parent: &Path, id: Uuid) -> Result<PartialFolder, String> {
    PartialFolder::replace(parent, &id.to_string()).map_err(text)
}

impl Sweeper {
    async fn record(&self, sweep: &SweepRow, finished: Finished) -> Result<(), String> {
        let Finished {
            id,
            folder,
            report,
            refused,
        } = finished;
        let folder = folder?;
        source_days::put_refused_candles(&self.builder.pool, &refused)
            .await
            .map_err(text)?;
        let bytes = storage::bytes_under(folder.path()).map_err(text)?;
        let report = counted(report, bytes)?;
        let trial = relative(sweep.owner_id, id);
        let daily = format!("{trial}/{ANALYSIS_DIR}/{BASE_VIEW}/{VIEW_DIR}/{DAILY_FILE}");
        let now = self.builder.clock.now();
        let mut transaction = self.builder.pool.begin().await.map_err(text)?;
        sweeps::count_trial(&mut transaction, sweep.id)
            .await
            .map_err(text)?;
        runs::mark_done(&mut transaction, id, &report, now)
            .await
            .map_err(text)?;
        trials::record(&mut transaction, id, trials::FROM_TRIAL, None, &daily, now)
            .await
            .map_err(text)?;
        folder.commit(transaction).await.map_err(text)
    }

    async fn report(&self, job: &JobRow, sweep: &SweepRow, before: usize, step: &TrialProgress) {
        let progress = json!({
            "trials_done": before + step.trials_done,
            "trials_running": step.trials_running,
            "trials_total": sweep.trials_total,
            "days_done": step.days_done,
            "days_total": step.days_total,
        });
        if let Err(error) = queue::set_progress(&self.builder.pool, job.id, &progress).await {
            tracing::warn!("sweep: progress not written: {error}");
        }
    }

    pub(crate) async fn wave(
        &self,
        job: &JobRow,
        sweep: &SweepRow,
        document: &Arc<Document>,
        tables: &Arc<Tables>,
        run: &RunRow,
        wave: Wave,
    ) -> Result<(), String> {
        let Wave { pending, embargo } = wave;
        let builder = &self.builder;
        let fields = fields_of(run)?;
        let source = builder.trial_source(run, &fields, document, tables)?;
        let threads = Threads::read(&builder.pool).await?;
        tracing::info!("sweep {}: trials on {threads:?}", sweep.id);
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let (progress, mut reported) = watch::channel(None::<TrialProgress>);
        let (finished, mut heard) = mpsc::channel::<Finished>(FINISHED_HELD);
        let parent = runs_folder(&builder.app_data, sweep.owner_id);
        let archive = builder.archive.clone();
        let candle_files = builder.candles.clone();
        let accepted = accepted_of(&job.target.0);
        let strategy = StrategyVersion {
            strategy_id: sweep.strategy_id.to_string(),
            version: sweep.strategy_version as u32,
        };
        let before = sweep.trials_done as usize;
        let (document, tables) = (document.clone(), tables.clone());
        let sweep_id = sweep.id;
        let mut task = tokio::task::spawn_blocking(move || {
            let brokerage = tables.plan(name(&document));
            let input = RunInput {
                document: &document,
                strategy: &strategy,
                fields,
                brokerage,
                archive: &archive,
                tables: AdminRows {
                    sessions: &tables.sessions,
                    lot_sizes: &tables.lot_sizes,
                    charges: &tables.charges,
                    holidays: &tables.holidays,
                    ticks: &tables.ticks,
                },
                catalogue: &source.catalogue,
                folder: &parent,
                store: source.store.as_ref(),
            };
            let folders = Folders {
                archive: &archive,
                candles: candle_files.as_deref(),
            };
            let left = days_not_run(&document, &fields, folders);
            let mut partials = Vec::with_capacity(pending.len());
            for one in &pending {
                let partial = cleared(&parent, one.id)?;
                days_not_run::keep(partial.path(), &left)?;
                partials.push(Some(partial));
            }
            let paths: Vec<PathBuf> = partials
                .iter()
                .flatten()
                .map(|partial| partial.path().to_path_buf())
                .collect();
            let trials: Vec<Trial<'_>> = pending
                .iter()
                .zip(&paths)
                .map(|(one, folder)| Trial {
                    values: &one.values,
                    folder,
                })
                .collect();
            let extras = Extras {
                accepted,
                risk_free_rates: &tables.risk_free_rates,
                market_rows: &tables.market_rows,
                minute_rows: &tables.minute_rows,
                embargo,
            };
            let mut report = |step: &TrialProgress| {
                progress.send_replace(Some(*step));
            };
            let mut logged = false;
            let mut done = |index: usize, summary: &RunSummary| {
                if !logged {
                    log_archive_days("sweep", sweep_id, summary);
                    logged = true;
                }
                let Some(folder) = finish_trial(&mut partials[index], &stop) else {
                    return;
                };
                let report = report_of(summary);
                let id = pending[index].id;
                let refused = summary.refused_candles.clone();
                let one = Finished {
                    id,
                    folder,
                    report,
                    refused,
                };
                if finished.blocking_send(one).is_err() {
                    tracing::debug!("sweep: trial {id} ended after its job stopped");
                }
            };
            let waved = Waved {
                trials: &trials,
                threads,
                progress: &mut report,
                done: &mut done,
                stop: &stop,
            };
            source.run(&input, &extras, waved).map_err(text)
        });
        let mut listening = true;
        let ran = loop {
            tokio::select! {
                ended = &mut task => break ended.map_err(text)?,
                Some(one) = heard.recv() => self.record(sweep, one).await?,
                changed = reported.changed(), if listening => {
                    if changed.is_err() {
                        listening = false;
                        continue;
                    }
                    let step = *reported.borrow_and_update();
                    if let Some(step) = step {
                        self.report(job, sweep, before, &step).await;
                    }
                }
            }
        };
        while let Ok(one) = heard.try_recv() {
            self.record(sweep, one).await?;
        }
        ran
    }

    async fn attempt(&self, job: JobRow) -> Result<Outcome, String> {
        let id = sweep_of(&job).ok_or("the job names no sweep")?;
        let builder = &self.builder;
        let pool = &builder.pool;
        let sweep = sweeps::by_id(pool, id)
            .await
            .map_err(text)?
            .ok_or("the sweep is gone")?;
        let version = strategies::version(pool, sweep.strategy_id, sweep.strategy_version)
            .await
            .map_err(text)?
            .ok_or("the strategy version is gone")?;
        let spec = &version.spec.0;
        let document = validate(&spec.to_string())
            .document
            .ok_or("the saved strategy version no longer validates")?;
        let rows = sweeps::trials(pool, id).await.map_err(text)?;
        let first = rows.first().ok_or("the sweep has no trials")?;
        let run: RunRow = runs::by_id(pool, first.id)
            .await
            .map_err(text)?
            .ok_or("the trial is gone")?;
        let fields = fields_of(&run)?;
        let on_archive = fields.data_mode != DataMode::Ohlc;
        if on_archive && builder.awaiting(&job, &document, &fields).await? {
            return Ok(Outcome::Requeue(AWAITING_SCAN.to_string()));
        }
        let tables = Arc::new(builder.tables(&run, &document).await?);
        let folder = sweep_folder(&builder.app_data, sweep.owner_id, id);
        keep_rows(&folder, &tables)?;
        let most = sweep.trials_total.max(1) as usize;
        let declared = declared_values(&document, spec, most).map_err(text)?;
        let seed = sweep
            .seed
            .as_deref()
            .map(str::parse)
            .transpose()
            .map_err(text)?;
        let search = Search {
            search: &sweep.search,
            samples: sweep.samples.map(|samples| samples as usize),
            seed,
            most,
        };
        let picks = combinations(&declared, search).map_err(text)?;
        let carries_positions = !matches!(document.strategy_type, StrategyType::Intraday);
        let document = Arc::new(document);
        if sweep.kind == WALK_FORWARD {
            self.walk(&job, &sweep, &document, &tables, &picks).await?;
            return self.ended(&sweep, &folder, carries_positions).await;
        }
        let open = rows.iter().filter(|row| row.status != "done");
        let pending: Vec<Pending> = open
            .filter_map(|row| {
                let values = picks.get(row.trial_index as usize)?.clone();
                Some(Pending { id: row.id, values })
            })
            .collect();
        if !pending.is_empty() {
            let wave = Wave {
                pending,
                embargo: None,
            };
            self.wave(&job, &sweep, &document, &tables, &run, wave)
                .await?;
        }
        self.ended(&sweep, &folder, carries_positions).await
    }

    async fn ended(
        &self,
        sweep: &SweepRow,
        folder: &Path,
        carries_positions: bool,
    ) -> Result<Outcome, String> {
        let rows = sweeps::trials(&self.builder.pool, sweep.id)
            .await
            .map_err(text)?;
        write_summary(folder, &rows)?;
        self.validated(sweep, &rows, folder, carries_positions)
            .await?;
        let done = json!({ "folder": sweep_relative(sweep.owner_id, sweep.id) });
        Ok(Outcome::Done(Some(done)))
    }
}
