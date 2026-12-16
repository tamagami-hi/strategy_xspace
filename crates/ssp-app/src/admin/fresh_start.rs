use crate::admin::console::{ConsoleError, block_on, connect, finish};
use crate::admin::fresh_start_files::{Rows, removed};
use crate::config::AppConfig;
use crate::db::audit::{self, AuditEvent};
use crate::db::serving;
use serde::Serialize;
use sqlx::{Connection, PgPool};
use ssp_core::results::restamp::restamp;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct FreshStart {
    pub series_kept: u64,
    pub series_gone: u64,
    pub series_rewritten: u64,
    pub runs_removed: u64,
    pub partials_removed: u64,
    pub sweeps_removed: u64,
    pub analyses_removed: u64,
    pub trials_removed: u64,
    pub deleted_removed: u64,
    pub kept_by_row: u64,
    pub left: Vec<String>,
    pub unreadable: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum FreshStartError {
    #[error(
        "ssp-app is serving this database: stop it first, since the fresh start removes folders a running app may write"
    )]
    Serving,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(sqlx::FromRow)]
struct Trial {
    id: Uuid,
    owner_id: Uuid,
    daily_path: String,
}

pub fn run_fresh_start() -> u8 {
    finish(block_on(async {
        let config =
            AppConfig::from_lookup(|name| std::env::var(name).ok()).map_err(anyhow::Error::from)?;
        let data = config.app_data_dir.ok_or(ConsoleError::NoDataDir)?;
        let pool = connect().await?;
        let done = fresh_start(&pool, &data, OffsetDateTime::now_utc())
            .await
            .map_err(anyhow::Error::from)?;
        Ok(done.to_string())
    }))
}

pub async fn fresh_start(
    pool: &PgPool,
    data: &Path,
    now: OffsetDateTime,
) -> Result<FreshStart, FreshStartError> {
    let lock = serving::alone(pool)
        .await?
        .ok_or(FreshStartError::Serving)?;
    let mut counts = FreshStart::default();
    keep_series(pool, data, &mut counts).await?;
    let rows = Rows::read(pool).await?;
    removed(data, &rows, &mut counts)?;
    let event = AuditEvent {
        action: "fresh_start_files",
        target_kind: Some("files"),
        detail: Some(serde_json::to_value(&counts).map_err(io::Error::other)?),
        ..AuditEvent::default()
    };
    let mut connection = pool.acquire().await?;
    audit::record(&mut connection, &event, now).await?;
    lock.close().await?;
    Ok(counts)
}

async fn keep_series(
    pool: &PgPool,
    data: &Path,
    counts: &mut FreshStart,
) -> Result<(), FreshStartError> {
    let trials: Vec<Trial> =
        sqlx::query_as("select id, owner_id, daily_path from trial_ledger order by owner_id, id")
            .fetch_all(pool)
            .await?;
    let mut owners: Vec<Uuid> = trials.iter().map(|trial| trial.owner_id).collect();
    owners.dedup();
    for owner in owners {
        let home = format!("users/{owner}/trials/");
        let mut transaction = pool.begin().await?;
        for trial in trials.iter().filter(|trial| trial.owner_id == owner) {
            let path = match trial.daily_path.starts_with(&home) {
                true => trial.daily_path.clone(),
                false => match copied(data, &trial.daily_path, &home, trial.id)? {
                    Some(path) => {
                        counts.series_kept += 1;
                        sqlx::query("update trial_ledger set daily_path = $2 where id = $1")
                            .bind(trial.id)
                            .bind(&path)
                            .execute(&mut *transaction)
                            .await?;
                        path
                    }
                    None => {
                        counts.series_gone += 1;
                        continue;
                    }
                },
            };
            rewritten(data, &path, counts);
        }
        transaction.commit().await?;
    }
    Ok(())
}

fn copied(data: &Path, from: &str, home: &str, trial: Uuid) -> io::Result<Option<String>> {
    let path = format!("{home}{trial}.parquet");
    let to = data.join(&path);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::copy(data.join(from), to) {
        Ok(_) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn rewritten(data: &Path, path: &str, counts: &mut FreshStart) {
    if !data.join(path).is_file() {
        return;
    }
    match restamp(&data.join(path)) {
        Ok(true) => counts.series_rewritten += 1,
        Ok(false) => {}
        Err(_) => counts.unreadable.push(path.to_string()),
    }
}

impl FreshStart {
    fn removed(&self) -> u64 {
        self.runs_removed
            + self.partials_removed
            + self.sweeps_removed
            + self.analyses_removed
            + self.trials_removed
            + self.deleted_removed
    }
}

impl fmt::Display for FreshStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.series_kept + self.series_rewritten + self.removed() {
            0 => write!(f, "the fresh start found nothing to copy or remove")?,
            _ => write!(
                f,
                "the fresh start kept {} trial series ({} already gone, {} rewritten at ssp_schema 2) \
                 and removed {} run folders, {} partial run folders, {} sweep folders, \
                 {} analysis folders, {} trial series and {} entries of .deleted",
                self.series_kept,
                self.series_gone,
                self.series_rewritten,
                self.runs_removed,
                self.partials_removed,
                self.sweeps_removed,
                self.analyses_removed,
                self.trials_removed,
                self.deleted_removed,
            )?,
        }
        write!(
            f,
            "; {} kept because a row names them; {} paths left",
            self.kept_by_row,
            self.left.len()
        )?;
        if !self.left.is_empty() {
            write!(f, ": {}", self.left.join(", "))?;
        }
        if !self.unreadable.is_empty() {
            write!(
                f,
                "; {} series unreadable, left as they were: {}",
                self.unreadable.len(),
                self.unreadable.join(", ")
            )?;
        }
        Ok(())
    }
}
