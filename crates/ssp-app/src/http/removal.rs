use crate::auth::session::SignedIn;
use crate::db::run_delete::{self, Comparison, Refusal, Trial};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::jobs::builder::run_folder;
use axum::http::StatusCode;
use sqlx::PgConnection;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

const DELETED: &str = ".deleted";
const TRIALS: &str = "trials";

pub(crate) struct Place {
    pub(crate) data: Option<PathBuf>,
    pub(crate) owner: Uuid,
    pub(crate) now: OffsetDateTime,
}

pub(crate) struct Folder {
    pub(crate) what: &'static str,
    pub(crate) id: Uuid,
    pub(crate) at: PathBuf,
}

struct Kept {
    trial: Uuid,
    path: Option<String>,
}

pub(crate) fn refused(refusal: Refusal) -> ApiError {
    match refusal {
        Refusal::NotFound => ApiError::not_found(),
        Refusal::Conflict(problem) => ApiError::conflict(problem),
    }
}

pub(crate) async fn to_its_end(
    removal: impl Future<Output = Result<(), ApiError>> + Send + 'static,
) -> Result<StatusCode, ApiError> {
    tokio::spawn(removal).await.map_err(ApiError::internal)??;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn blocking<T: Send + 'static>(
    files: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    tokio::task::spawn_blocking(files).await?
}

pub(crate) fn parent_made(of: &Path) -> io::Result<()> {
    of.parent().map_or(Ok(()), fs::create_dir_all)
}

pub(crate) fn aside_for(data: &Path, owner: Uuid, id: Uuid) -> PathBuf {
    let deleted = data.join("users").join(owner.to_string()).join(DELETED);
    deleted.join(format!("{id}.{}", Uuid::now_v7()))
}

fn kept_copy(data: &Path, from: &str, to: &str) -> io::Result<bool> {
    let (from, to) = (data.join(from), data.join(to));
    parent_made(&to)?;
    match fs::copy(from, to) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn kept_series(data: &Path, owner: Uuid, trials: &[Trial]) -> io::Result<Vec<Kept>> {
    let kept = |trial: &Trial| {
        let path = format!("users/{owner}/{TRIALS}/{}.parquet", trial.id);
        let found = kept_copy(data, &trial.daily_path, &path)?;
        Ok(Kept {
            trial: trial.id,
            path: found.then_some(path),
        })
    };
    trials.iter().map(kept).collect()
}

fn removed(data: &Path, owner: Uuid, id: Uuid, folder: &Path) -> io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    let aside = aside_for(data, owner, id);
    parent_made(&aside)?;
    fs::rename(folder, &aside)?;
    fs::remove_dir_all(aside)
}

impl Place {
    pub(crate) fn of(state: &AppState, signed: &SignedIn) -> Self {
        Self {
            data: state.app_data.clone(),
            owner: signed.user.id,
            now: state.clock.now(),
        }
    }

    pub(crate) async fn keep_series(
        &self,
        connection: &mut PgConnection,
        trials: Vec<Trial>,
    ) -> Result<(), ApiError> {
        let Some(data) = self.data.clone() else {
            return Ok(());
        };
        let owner = self.owner;
        let kept = blocking(move || kept_series(&data, owner, &trials))
            .await
            .map_err(ApiError::internal)?;
        for Kept { trial, path } in kept {
            match path {
                Some(path) => run_delete::move_trial(connection, trial, &path).await?,
                None => tracing::warn!("runs: trial {trial} had no series to keep"),
            }
        }
        Ok(())
    }

    pub(crate) fn run(&self, what: &'static str, id: Uuid) -> Option<Folder> {
        let at = run_folder(self.data.as_deref()?, self.owner, id);
        Some(Folder { what, id, at })
    }

    pub(crate) fn comparisons(&self, found: Vec<Comparison>) -> Vec<Folder> {
        let Some(data) = &self.data else {
            return Vec::new();
        };
        let folder = |found: Comparison| Folder {
            what: "analyses: the folder of comparison",
            id: found.id,
            at: data.join(found.output_path),
        };
        found.into_iter().map(folder).collect()
    }

    pub(crate) async fn clear(&self, folders: Vec<Folder>) {
        let Some(data) = self.data.clone() else {
            return;
        };
        let owner = self.owner;
        let clearing = blocking(move || {
            for Folder { what, id, at } in folders {
                if let Err(error) = removed(&data, owner, id, &at) {
                    tracing::warn!("{what} {id} stayed: {error}");
                }
            }
            Ok(())
        });
        if let Err(error) = clearing.await {
            tracing::warn!("removal: folders of {owner} stayed: {error}");
        }
    }
}
