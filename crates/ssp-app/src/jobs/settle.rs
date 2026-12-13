use crate::jobs::builder::{self, RunEnd};
use crate::jobs::market_read::{self, ReadEnd};
use crate::jobs::queue;
use crate::jobs::runner::{Outcome, REQUEUED_AT_OPEN, Runner};
use crate::jobs::sweep_end::{self, SweepEnd};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    Open,
    Cancel,
}

pub(super) enum Ended {
    Finished(Outcome),
    Stopped(Stop),
}

impl Runner {
    pub(super) async fn settle(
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
