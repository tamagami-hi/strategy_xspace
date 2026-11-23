use sqlx::{Postgres, Transaction};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) struct Uncommitted {
    folder: PathBuf,
    removed: bool,
}

impl Uncommitted {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            removed: true,
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.folder
    }

    pub(crate) fn moved_to(&mut self, folder: PathBuf) {
        self.folder = folder;
    }

    pub(crate) async fn commit(
        self,
        transaction: Transaction<'static, Postgres>,
    ) -> sqlx::Result<()> {
        self.settled_by(transaction.commit()).await
    }

    async fn settled_by(
        self,
        commit: impl Future<Output = sqlx::Result<()>> + Send + 'static,
    ) -> sqlx::Result<()> {
        let committing = tokio::spawn(async move {
            let mut folder = self;
            folder.removed = false;
            let committed = commit.await;
            folder.removed = committed.as_ref().is_err_and(refused);
            committed
        });
        committing.await.map_err(io::Error::from)?
    }
}

fn refused(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(_))
}

impl Drop for Uncommitted {
    fn drop(&mut self) {
        if !self.removed {
            return;
        }
        if let Err(error) = fs::remove_dir_all(&self.folder) {
            tracing::warn!("results: {} stayed: {error}", self.folder.display());
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/uncommitted.rs"]
mod tests;
