use crate::clock::Clock;
use crate::db::{runs, sweeps};
use crate::jobs::builder::{self, RunEnd};
use crate::jobs::market_read::{self, ReadEnd};
use crate::jobs::queue::{self, CHANNEL, JobRow, Kind, RENEW_EVERY};
use crate::jobs::sweep::sweep_of;
use crate::jobs::sweep_end::{self, SweepEnd};
use crate::jobs::watch::Watch;
use crate::jobs::{analysis, candle_watch, hold, lot_refresh, rate_import};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use ssp_core::archive::layout::{MatrixKind, list_chain_days, matrix_day_files};
use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use time::{Date, OffsetDateTime};
use tokio::task::{JoinHandle, JoinSet};
use uuid::Uuid;

pub const REQUEUED_AT_OPEN: &str = "requeued_at_open";
const CANCELLED: &str = "cancelled";
pub const ARCHIVE_POLL: time::Duration = time::Duration::minutes(1);

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done(Option<Value>),
    Failed(String),
    Requeue(String),
}

pub type Handler =
    Arc<dyn Fn(JobRow) -> Pin<Box<dyn Future<Output = Outcome> + Send>> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Open,
    Cancel,
}

enum Ended {
    Finished(Outcome),
    Stopped(Stop),
}

#[derive(Clone)]
pub struct Runner {
    pub pool: PgPool,
    pub clock: Arc<dyn Clock>,
    pub worker: String,
    pub handlers: HashMap<Kind, Handler>,
    pub tick: Duration,
    pub archive: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub span_configured: bool,
    pub rates: Option<PathBuf>,
    pub candles: Option<PathBuf>,
}

struct AbortOnDrop(JoinHandle<Outcome>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub struct StopOnDrop(pub Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Runner {
    pub async fn run(self) {
        let mut listener = self.listen().await;
        let mut running = JoinSet::new();
        let mut watch = Watch::default();
        loop {
            if let Err(error) = self.tick_once(&mut running, &mut watch).await {
                tracing::warn!("jobs: {error}");
            }
            while running.try_join_next().is_some() {}
            match listener.as_mut() {
                Some(listener) => {
                    if let Ok(Err(error)) = tokio::time::timeout(self.tick, listener.recv()).await {
                        tracing::warn!("jobs: the {CHANNEL} listener failed: {error}");
                        tokio::time::sleep(self.tick).await;
                    }
                }
                None => tokio::time::sleep(self.tick).await,
            }
        }
    }

    async fn listen(&self) -> Option<PgListener> {
        let mut listener = match PgListener::connect_with(&self.pool).await {
            Ok(listener) => listener,
            Err(error) => {
                tracing::warn!("jobs: no {CHANNEL} listener, polling only: {error}");
                return None;
            }
        };
        match listener.listen(CHANNEL).await {
            Ok(()) => Some(listener),
            Err(error) => {
                tracing::warn!("jobs: LISTEN {CHANNEL} failed, polling only: {error}");
                None
            }
        }
    }

    async fn release_lapsed(&self, now: OffsetDateTime) -> sqlx::Result<()> {
        let mut transaction = self.pool.begin().await?;
        for job in queue::release_lapsed(&mut *transaction, now).await? {
            if let Some(analysis) = analysis::analysis_of(&job) {
                analysis::mirror(&mut transaction, self.data.as_deref(), analysis, &job, now)
                    .await?;
                continue;
            }
            if let Some(sweep) = sweep_of(&job) {
                let end = match job.error.as_deref() {
                    Some(error) if job.status == "failed" => SweepEnd::Failed(error),
                    _ if job.status == CANCELLED => SweepEnd::Cancelled,
                    _ => SweepEnd::Queued,
                };
                let data = self.data.as_deref();
                sweep_end::mirror(&mut transaction, data, sweep, end, now).await?;
                continue;
            }
            let Some(run) = builder::run_of(&job) else {
                continue;
            };
            let end = match job.error.as_deref() {
                Some(error) if job.status == "failed" => RunEnd::Failed(error),
                _ if job.status == CANCELLED => RunEnd::Cancelled,
                _ => RunEnd::Queued,
            };
            builder::mirror(&mut transaction, run, end, now).await?;
        }
        transaction.commit().await
    }

    async fn tick_once(&self, running: &mut JoinSet<()>, watch: &mut Watch) -> anyhow::Result<()> {
        let now = self.clock.now();
        self.release_lapsed(now).await?;
        analysis::resume_full(&self.pool, now).await?;
        let hold = hold::current(&self.pool, now).await?;
        if let Some(date) = hold.closed_after_session(now)
            && watch.due(now)
            && watch.grew(date, self.day_files(date), now)
            && !queue::has_queued(&self.pool, Kind::RegistryCheck).await?
        {
            let mut connection = self.pool.acquire().await?;
            let target = json!({ "after_close": date.to_string() });
            queue::enqueue(&mut connection, None, Kind::RegistryCheck, &target, now).await?;
            tracing::info!("jobs: registry_check queued after the close of {date}");
        }
        if self.handlers.contains_key(&Kind::LotRefresh)
            && let Some(date) = lot_refresh::download_day(&hold, now)
        {
            lot_refresh::queue_for_day(&self.pool, date, now).await?;
        }
        if let Some(rates) = &self.rates {
            rate_import::after_close(&self.pool, rates, &hold, watch, now).await?;
        }
        if let Some(root) = &self.candles {
            candle_watch::after_change(&self.pool, root, &mut watch.candles, now).await?;
        }
        if hold.holds_work() {
            return Ok(());
        }
        let kinds = self.handlers.keys().copied();
        let kinds: Vec<Kind> = kinds
            .filter(|kind| rate_import::claimable(*kind, &hold))
            .collect();
        while let Some(row) = self.claim_unheld(&kinds).await? {
            let runner = self.clone();
            running.spawn(async move { runner.supervise(row).await });
        }
        Ok(())
    }

    async fn claim_unheld(&self, kinds: &[Kind]) -> anyhow::Result<Option<JobRow>> {
        let mut transaction = self.pool.begin().await?;
        let claimed = queue::claim_in(&mut transaction, kinds, &self.worker, self.clock.now());
        let Some(row) = claimed.await? else {
            return Ok(None);
        };
        if hold::current(&self.pool, self.clock.now())
            .await?
            .holds_work()
        {
            return Ok(None);
        }
        transaction.commit().await?;
        Ok(Some(row))
    }

    fn day_files(&self, date: Date) -> usize {
        let Some(archive) = &self.archive else {
            return 0;
        };
        let chains = list_chain_days(archive, None).map_or(0, |listing| {
            listing.days.iter().filter(|day| day.date == date).count()
        });
        let matrices = MatrixKind::ALL.into_iter();
        let arrived =
            |kind: &MatrixKind| matches!(matrix_day_files(archive, *kind, date), Ok(Some(_)));
        chains + matrices.filter(arrived).count()
    }

    async fn supervise(self, row: JobRow) {
        let id = row.id;
        let Some(handler) = Kind::from_name(&row.kind)
            .and_then(|kind| self.handlers.get(&kind))
            .cloned()
        else {
            return;
        };
        match self.start(&row).await {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => tracing::warn!("jobs: {id} could not be marked running: {error}"),
        }
        let run = builder::run_of(&row);
        let sweep = sweep_of(&row);
        let read = market_read::analysis_of(&row);
        let mut work = AbortOnDrop(tokio::spawn(handler(row)));
        let mut renewed = self.clock.now();
        let ended = loop {
            tokio::select! {
                finished = &mut work.0 => {
                    break Ended::Finished(finished.unwrap_or_else(|error| {
                        Outcome::Failed(format!("the job's handler failed: {error}"))
                    }));
                }
                () = tokio::time::sleep(self.tick) => {}
            }
            let now = self.clock.now();
            if now - renewed >= RENEW_EVERY {
                match queue::renew(&self.pool, id, &self.worker, now).await {
                    Ok(true) => renewed = now,
                    Ok(false) => {
                        tracing::warn!("jobs: {id} lost its lease, so another runner may take it");
                        return;
                    }
                    Err(error) => {
                        tracing::warn!("jobs: {id}'s lease could not be renewed: {error}")
                    }
                }
            }
            if let Some(stop) = self.stop_reason(id, now).await {
                work.0.abort();
                break Ended::Stopped(stop);
            }
        };
        if let Err(error) = self.settle(id, run, sweep, read, ended).await {
            tracing::warn!("jobs: {id} could not be settled: {error}");
        }
    }

    async fn start(&self, row: &JobRow) -> sqlx::Result<bool> {
        if hold::current(&self.pool, self.clock.now())
            .await
            .is_ok_and(|hold| hold.holds_work())
        {
            if let Err(error) = queue::requeue(&self.pool, row.id, &self.worker, None).await {
                tracing::warn!("jobs: {} could not go back to the queue: {error}", row.id);
            }
            return Ok(false);
        }
        let mut transaction = self.pool.begin().await?;
        let marked = queue::mark_running(&mut *transaction, row.id, &self.worker).await?;
        if marked && let Some(run) = builder::run_of(row) {
            runs::mark_running(&mut transaction, run, self.clock.now()).await?;
        }
        if marked && let Some(sweep) = sweep_of(row) {
            sweeps::mark_running(&mut transaction, sweep).await?;
        }
        if marked && let Some(analysis) = market_read::analysis_of(row) {
            market_read::mark_running(&mut transaction, analysis).await?;
        }
        transaction.commit().await?;
        Ok(marked)
    }

    async fn stop_reason(&self, id: Uuid, now: OffsetDateTime) -> Option<Stop> {
        if queue::cancel_requested(&self.pool, id)
            .await
            .unwrap_or(false)
        {
            return Some(Stop::Cancel);
        }
        hold::current(&self.pool, now)
            .await
            .is_ok_and(|hold| hold.holds_work())
            .then_some(Stop::Open)
    }

    async fn settle(
        &self,
        id: Uuid,
        run: Option<Uuid>,
        sweep: Option<Uuid>,
        read: Option<Uuid>,
        ended: Ended,
    ) -> sqlx::Result<()> {
        let now = self.clock.now();
        let worker = self.worker.as_str();
        let mut transaction = self.pool.begin().await?;
        let ended = cancel_wins(&mut transaction, id, ended).await?;
        let settled = match &ended {
            Ended::Finished(Outcome::Done(summary)) => {
                let summary = summary.as_ref();
                queue::finish(&mut transaction, id, worker, "done", None, summary, now).await?
            }
            Ended::Finished(Outcome::Failed(error)) => {
                tracing::warn!("jobs: {id} failed: {error}");
                let error = Some(error.as_str());
                queue::finish(&mut transaction, id, worker, "failed", error, None, now).await?
            }
            Ended::Finished(Outcome::Requeue(reason)) => {
                queue::requeue(&mut *transaction, id, worker, Some(reason)).await?
            }
            Ended::Stopped(Stop::Cancel) => {
                queue::finish(&mut transaction, id, worker, "cancelled", None, None, now).await?
            }
            Ended::Stopped(Stop::Open) => {
                let requeued =
                    queue::requeue(&mut *transaction, id, worker, Some(REQUEUED_AT_OPEN)).await?;
                if requeued {
                    tracing::info!("jobs: {id} stopped at the open and queued again");
                }
                requeued
            }
        };
        if let Some(run) = run.filter(|_| settled) {
            let end = match &ended {
                Ended::Finished(Outcome::Done(summary)) => RunEnd::Done {
                    summary: summary.as_ref(),
                    margin: self.span_configured,
                },
                Ended::Finished(Outcome::Failed(error)) => RunEnd::Failed(error),
                Ended::Stopped(Stop::Cancel) => RunEnd::Cancelled,
                Ended::Finished(Outcome::Requeue(_)) | Ended::Stopped(Stop::Open) => RunEnd::Queued,
            };
            builder::mirror(&mut transaction, run, end, now).await?;
        }
        if let Some(sweep) = sweep.filter(|_| settled) {
            let end = match &ended {
                Ended::Finished(Outcome::Done(_)) => SweepEnd::Done,
                Ended::Finished(Outcome::Failed(error)) => SweepEnd::Failed(error),
                Ended::Stopped(Stop::Cancel) => SweepEnd::Cancelled,
                Ended::Finished(Outcome::Requeue(_)) | Ended::Stopped(Stop::Open) => {
                    SweepEnd::Queued
                }
            };
            let data = self.data.as_deref();
            sweep_end::mirror(&mut transaction, data, sweep, end, now).await?;
        }
        if let Some(analysis) = read.filter(|_| settled) {
            let end = match &ended {
                Ended::Finished(Outcome::Done(_)) => ReadEnd::Done,
                Ended::Finished(Outcome::Failed(error)) => ReadEnd::Failed(error),
                Ended::Stopped(Stop::Cancel) => ReadEnd::Cancelled,
                Ended::Finished(Outcome::Requeue(_)) | Ended::Stopped(Stop::Open) => {
                    ReadEnd::Queued
                }
            };
            let data = self.data.as_deref();
            market_read::mirror(&mut transaction, data, analysis, end, now).await?;
        }
        transaction.commit().await?;
        if !settled {
            tracing::warn!("jobs: {id} was no longer this runner's when it ended");
        }
        Ok(())
    }
}

async fn cancel_wins(
    transaction: &mut sqlx::PgConnection,
    id: Uuid,
    ended: Ended,
) -> sqlx::Result<Ended> {
    let gives_back = matches!(
        ended,
        Ended::Finished(Outcome::Requeue(_)) | Ended::Stopped(Stop::Open)
    );
    if gives_back && queue::stop_asked(&mut *transaction, id).await? {
        return Ok(Ended::Stopped(Stop::Cancel));
    }
    Ok(ended)
}
