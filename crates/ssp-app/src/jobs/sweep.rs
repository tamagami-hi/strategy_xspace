use crate::db::runs::{self, RunRow};
use crate::db::sweeps::{self, SweepRow, TrialRow};
use crate::db::{strategies, trials};
use crate::jobs::builder::{
    AWAITING_REGISTRATION, Builder, Tables, accepted_of, fields_of, relative, runs_folder, text,
};
use crate::jobs::charged::{
    BROKERAGE_ROWS, CHARGE_ROWS, LOT_SIZE_ROWS, brokerage_used, charges_used, lots_used,
};
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome, StopOnDrop};
use crate::jobs::storage;
use crate::jobs::sweep_plan::{Search, combinations, declared_values};
use serde_json::{Value, json};
use ssp_core::backtest::input::{AdminRows, RunFields};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::backtest::trials::{Trial, TrialProgress, run_trials};
use ssp_core::backtest::{Extras, RunInput, RunSummary};
use ssp_core::catalogue::build::Query;
use ssp_core::costs::brokerage::Plan;
use ssp_core::metrics::report::UNVERIFIED_RATES;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::write_json;
use ssp_core::results::summary::{SUMMARY_FILE, TrialSummary};
use ssp_core::results::table::write_table;
use ssp_core::results::view::{StrategyVersion, VIEW_DIR};
use ssp_core::spec::document::Document;
use ssp_core::spec::validate::validate;
use ssp_core::spec::values::ParamValues;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

pub const CHARGED_FILE: &str = "charged.json";
pub const WALK_FORWARD: &str = "walk_forward";
const TRIAL_THREADS: usize = 2;

pub struct Sweeper {
    pub builder: Arc<Builder>,
}

pub(crate) struct Pending {
    pub(crate) id: Uuid,
    pub(crate) values: ParamValues,
}

struct Finished {
    id: Uuid,
    folder: Result<PathBuf, String>,
    report: Value,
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

fn report_of(summary: &RunSummary) -> Result<Value, String> {
    let labels = &summary.metrics.labels;
    Ok(json!({
        "metrics": serde_json::to_value(&summary.metrics).map_err(text)?,
        "days_total": summary.days_total,
        "cost_rows_unverified": labels.iter().any(|label| label == UNVERIFIED_RATES),
    }))
}

fn cleared(parent: &Path, id: Uuid) -> Result<PartialFolder, String> {
    for leftover in [
        parent.join(format!(".{id}.partial")),
        parent.join(id.to_string()),
    ] {
        if leftover.exists() {
            fs::remove_dir_all(&leftover).map_err(text)?;
        }
    }
    PartialFolder::create(parent, &id.to_string()).map_err(text)
}

fn keep_rows(folder: &Path, tables: &Tables) -> Result<(), String> {
    let path = folder.join(CHARGED_FILE);
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(folder).map_err(text)?;
    let brokerage = tables.plan.as_ref().map(|(_, rows)| rows.as_slice());
    let brokerage = brokerage.unwrap_or_default();
    let every = |ids: &mut dyn Iterator<Item = i64>| ids.collect::<BTreeSet<i64>>();
    let rows = json!({
        CHARGE_ROWS: charges_used(&tables.charges, &every(&mut tables.charges.iter().map(|row| row.id)))?,
        BROKERAGE_ROWS: brokerage_used(brokerage, &every(&mut brokerage.iter().map(|row| row.id)))?,
        LOT_SIZE_ROWS: lots_used(&tables.lot_sizes, &every(&mut tables.lot_sizes.iter().map(|row| row.id)))?,
    });
    write_json(&path, &rows).map_err(text)
}

fn summary_rows(rows: &[TrialRow]) -> Vec<TrialSummary> {
    let done = rows.iter().filter(|row| row.status == "done");
    let line = |row: &TrialRow| {
        let json_of = |value: Option<&Value>| value.unwrap_or(&Value::Null).to_string();
        TrialSummary {
            run_id: row.id.to_string(),
            trial_index: row.trial_index,
            is_oos: row.is_oos,
            window_index: row.window_index,
            parameters: json_of(row.parameters.as_ref().map(|parameters| &parameters.0)),
            metrics: json_of(row.metrics.as_ref().map(|metrics| &metrics.0)),
        }
    };
    done.map(line).collect()
}

fn write_summary(folder: &Path, rows: &[TrialRow]) -> Result<(), String> {
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    fs::create_dir_all(&view).map_err(text)?;
    let lines = summary_rows(rows);
    write_table(&folder.join(SUMMARY_FILE), &lines).map_err(text)?;
    write_table(&view.join(SUMMARY_FILE), &lines).map_err(text)
}

impl Sweeper {
    async fn record(&self, sweep: &SweepRow, finished: Finished) -> Result<(), String> {
        let Finished { id, folder, report } = finished;
        let folder = folder?;
        let bytes = storage::bytes_under(&folder).map_err(text)?;
        let mut report = report;
        report["results_bytes"] = json!(bytes);
        let trial = relative(sweep.owner_id, id);
        let daily = format!("{trial}/{ANALYSIS_DIR}/{BASE_VIEW}/{VIEW_DIR}/{DAILY_FILE}");
        let now = self.builder.clock.now();
        let mut transaction = self.builder.pool.begin().await.map_err(text)?;
        runs::mark_done(&mut transaction, id, &report, now)
            .await
            .map_err(text)?;
        trials::record(&mut transaction, id, trials::FROM_TRIAL, None, &daily, now)
            .await
            .map_err(text)?;
        sweeps::count_trial(&mut transaction, sweep.id)
            .await
            .map_err(text)?;
        transaction.commit().await.map_err(text)
    }

    async fn report(&self, job: &JobRow, sweep: &SweepRow, before: usize, step: &TrialProgress) {
        let progress = json!({
            "trials_done": before + step.trials_done,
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
        fields: RunFields,
        pending: Vec<Pending>,
    ) -> Result<(), String> {
        let builder = &self.builder;
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: fields.include_untrusted_days,
        };
        let catalogue = builder
            .catalogues
            .answer(&query)
            .ok_or("the catalogue is not built")?;
        let registry = builder
            .catalogues
            .registry()
            .ok_or("the registry is not read")?;
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let (progress, mut reported) = watch::channel(None::<TrialProgress>);
        let (finished, mut heard) = mpsc::unbounded_channel::<Finished>();
        let parent = runs_folder(&builder.app_data, sweep.owner_id);
        let archive = builder.archive.clone();
        let accepted = accepted_of(&job.target.0);
        let strategy = StrategyVersion {
            strategy_id: sweep.strategy_id.to_string(),
            version: sweep.strategy_version as u32,
        };
        let before = sweep.trials_done as usize;
        let store = builder.store_of(&fields);
        let (document, tables) = (document.clone(), tables.clone());
        let mut task = tokio::task::spawn_blocking(move || {
            let brokerage = tables.plan.as_ref().map(|(name, rows)| Plan { name, rows });
            let input = RunInput {
                document: &document,
                strategy: &strategy,
                fields,
                brokerage,
                archive: &archive,
                registry: &registry,
                tables: AdminRows {
                    sessions: &tables.sessions,
                    lot_sizes: &tables.lot_sizes,
                    charges: &tables.charges,
                },
                catalogue: &catalogue,
                folder: &parent,
                store: store.as_ref(),
            };
            let mut partials = Vec::with_capacity(pending.len());
            for one in &pending {
                partials.push(Some(cleared(&parent, one.id)?));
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
            };
            let mut report = |step: &TrialProgress| {
                progress.send_replace(Some(*step));
            };
            let mut done = |index: usize, summary: &RunSummary| {
                let kept = partials[index].take().map(PartialFolder::finish);
                let folder = kept.ok_or("the trial finished twice".to_string());
                let folder = folder.and_then(|kept| kept.map_err(text));
                let report = report_of(summary).unwrap_or(Value::Null);
                let id = pending[index].id;
                if finished.send(Finished { id, folder, report }).is_err() {
                    tracing::debug!("sweep: trial {id} ended after its job stopped");
                }
            };
            let ran = run_trials(
                &input,
                &extras,
                &trials,
                TRIAL_THREADS,
                &mut report,
                &mut done,
                &stop,
            );
            for left in paths.iter().filter(|path| path.exists()) {
                if let Err(error) = fs::remove_dir_all(left) {
                    tracing::warn!("sweep: {} stayed: {error}", left.display());
                }
            }
            ran.map_err(text)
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
        if builder.awaiting(&job, &document, &fields).await? {
            return Ok(Outcome::Requeue(AWAITING_REGISTRATION.to_string()));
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
        let document = Arc::new(document);
        if sweep.kind == WALK_FORWARD {
            self.walk(&job, &sweep, &document, &tables, &picks).await?;
            return self.ended(&sweep, &folder).await;
        }
        let open = rows.iter().filter(|row| row.status != "done");
        let pending: Vec<Pending> = open
            .filter_map(|row| {
                let values = picks.get(row.trial_index as usize)?.clone();
                Some(Pending { id: row.id, values })
            })
            .collect();
        if !pending.is_empty() {
            self.wave(&job, &sweep, &document, &tables, fields, pending)
                .await?;
        }
        self.ended(&sweep, &folder).await
    }

    async fn ended(&self, sweep: &SweepRow, folder: &Path) -> Result<Outcome, String> {
        let rows = sweeps::trials(&self.builder.pool, sweep.id)
            .await
            .map_err(text)?;
        write_summary(folder, &rows)?;
        self.validated(sweep, &rows, folder).await?;
        let done = json!({ "folder": sweep_relative(sweep.owner_id, sweep.id) });
        Ok(Outcome::Done(Some(done)))
    }
}
