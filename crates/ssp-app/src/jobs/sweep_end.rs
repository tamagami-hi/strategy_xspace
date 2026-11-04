use crate::db::settings;
use crate::db::sweeps;
use crate::jobs::analysis;
use crate::jobs::storage;
use crate::jobs::sweep::{sweep_folder, sweep_relative};
use sqlx::PgConnection;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use std::path::Path;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepEnd<'a> {
    Done,
    Failed(&'a str),
    Cancelled,
    Queued,
}

fn measured(data: Option<&Path>, owner: Uuid, sweep: Uuid) -> i64 {
    let Some(data) = data else {
        return 0;
    };
    let folder = sweep_folder(data, owner, sweep);
    match storage::bytes_under(&folder).map(i64::try_from) {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(error)) => {
            tracing::warn!("sweep: {sweep} not measured: {error}");
            0
        }
        Err(error) => {
            tracing::warn!("sweep: {sweep} not measured: {error}");
            0
        }
    }
}

pub async fn mirror(
    connection: &mut PgConnection,
    data: Option<&Path>,
    sweep: Uuid,
    end: SweepEnd<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    if end == SweepEnd::Queued {
        return sweeps::mark_queued(connection, sweep).await;
    }
    let Some(owner) = sweeps::owner_of(connection, sweep).await? else {
        return Ok(());
    };
    let bytes = measured(data, owner, sweep);
    match end {
        SweepEnd::Done => {
            settings::lock(connection).await?;
            sweeps::end(connection, sweep, "done", None, bytes, now).await?;
            let base = sweep_relative(owner, sweep);
            let output = format!("{base}/{ANALYSIS_DIR}/{BASE_VIEW}");
            analysis::queue_sweep(connection, sweep, owner, &output, now).await
        }
        SweepEnd::Failed(error) => {
            sweeps::end(connection, sweep, "failed", Some(error), bytes, now).await
        }
        SweepEnd::Cancelled => sweeps::end(connection, sweep, "cancelled", None, bytes, now).await,
        SweepEnd::Queued => Ok(()),
    }
}
