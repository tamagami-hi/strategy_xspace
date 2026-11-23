use crate::auth::session::SignedIn;
use crate::db::analysis_delete::{self, Gone};
use crate::db::settings;
use crate::http::AppState;
use crate::http::analyses::MANIFEST;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::http::removal::{Place, aside_for, blocking, parent_made, refused, to_its_end};
use crate::jobs::market_read::reads_market;
use crate::jobs::storage::{VIEW_FOLDER, output_bytes};
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use ssp_core::results::json::read_json;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const JOB: &str = "job.json";
const COMPARE: &str = "compare";

struct Left {
    data: PathBuf,
    owner: Uuid,
    id: Uuid,
    gone: Gone,
}

#[derive(Clone, Copy)]
enum Outputs {
    Whole,
    BesideTheView,
    Another { writer: Uuid, bytes: Option<i64> },
    Nobody,
}

fn written_by(folder: &Path) -> Option<Uuid> {
    [MANIFEST, JOB].into_iter().find_map(|name| {
        let record: Value = read_json(&folder.join(name)).ok()?;
        record["analysis_id"].as_str()?.parse().ok()
    })
}

fn emptied(aside: &Path) -> io::Result<()> {
    match fs::remove_dir_all(aside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

impl Left {
    fn folder(&self) -> PathBuf {
        self.data.join(&self.gone.output_path)
    }

    fn outputs(&self, shared: bool) -> Outputs {
        let folder = self.folder();
        let own_folder = self.gone.subject_kind == COMPARE || reads_market(&self.gone.kind);
        if own_folder && !shared {
            return Outputs::Whole;
        }
        match written_by(&folder) {
            Some(writer) if writer == self.id => Outputs::BesideTheView,
            Some(writer) => Outputs::Another {
                writer,
                bytes: match self.gone.results_bytes {
                    Some(0) => None,
                    _ => output_bytes(&folder),
                },
            },
            None => Outputs::Nobody,
        }
    }

    fn move_to(&self, aside: &Path, outputs: Outputs) -> io::Result<()> {
        let folder = self.folder();
        let whole = match outputs {
            Outputs::Whole => true,
            Outputs::BesideTheView => !folder.join(VIEW_FOLDER).exists(),
            Outputs::Another { .. } | Outputs::Nobody => return Ok(()),
        };
        if !folder.exists() {
            return Ok(());
        }
        parent_made(aside)?;
        if whole {
            return fs::rename(folder, aside);
        }
        fs::create_dir(aside)?;
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_name() != VIEW_FOLDER {
                fs::rename(entry.path(), aside.join(entry.file_name()))?;
            }
        }
        Ok(())
    }

    async fn recount(&self, connection: &mut PgConnection, outputs: Outputs) -> sqlx::Result<()> {
        let path = &self.gone.output_path;
        match outputs {
            Outputs::Whole | Outputs::BesideTheView => {
                analysis_delete::nothing_counted(connection, path).await
            }
            Outputs::Another {
                writer,
                bytes: Some(bytes),
            } => analysis_delete::counted_by(connection, path, writer, bytes).await,
            Outputs::Another { bytes: None, .. } | Outputs::Nobody => Ok(()),
        }
    }

    async fn clear(self, pool: &PgPool) -> anyhow::Result<()> {
        let mut holding = pool.begin().await?;
        settings::lock(&mut holding).await?;
        let others = analysis_delete::others_at(&mut holding, &self.gone.output_path).await?;
        if others.going {
            return Ok(holding.commit().await?);
        }
        let (left, outputs) = blocking(move || {
            let outputs = self.outputs(others.any);
            Ok((self, outputs))
        })
        .await?;
        left.recount(&mut holding, outputs).await?;
        let aside = aside_for(&left.data, left.owner, left.id);
        let to = aside.clone();
        let moved = blocking(move || left.move_to(&to, outputs)).await;
        holding.commit().await?;
        let cleared = blocking(move || emptied(&aside)).await;
        Ok(moved.and(cleared)?)
    }
}

async fn gone(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let place = Place::of(state, signed);
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let gone = analysis_delete::remove(&mut transaction, place.owner, id, place.now)
        .await?
        .map_err(refused)?;
    transaction.commit().await?;
    let Some(data) = place.data else {
        return Ok(());
    };
    let owner = place.owner;
    let left = Left {
        data,
        owner,
        id,
        gone,
    };
    if let Err(error) = left.clear(pool).await {
        tracing::warn!("analyses: the outputs of {id} stayed: {error}");
    }
    Ok(())
}

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    to_its_end(async move { gone(&state, &signed, id).await }).await
}
