use crate::admin::rate_import::{open_changes, stored_files};
use crate::db::{jobs, rate_rows};
use crate::http::error::ApiError;
use crate::jobs::queue::Kind;
use sqlx::PgPool;
use ssp_core::rates::files::{Change, RateFiles};
use ssp_core::rates::plan::plan;
use ssp_core::tables::RiskFreeRateRow;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Debug)]
struct Import {
    id: Uuid,
    files: Option<RateFiles>,
    rows: Option<Vec<RiskFreeRateRow>>,
    open: Vec<Change>,
}

impl Import {
    async fn read(pool: &PgPool, id: Uuid) -> sqlx::Result<Self> {
        let progress = jobs::progress_of(pool, id).await?.unwrap_or_default();
        let files = stored_files(&progress)
            .inspect_err(|refusal| {
                tracing::warn!("RBI's undated changes are not told, import {id}: {refusal}");
            })
            .unwrap_or_default();
        Ok(Self {
            id,
            files,
            rows: None,
            open: Vec::new(),
        })
    }

    fn against(self, rows: Vec<RiskFreeRateRow>) -> Self {
        let planned = self.files.as_ref().map(|files| plan(&rows, files));
        Self {
            open: planned
                .iter()
                .flat_map(|planned| open_changes(planned).cloned())
                .collect(),
            rows: Some(rows),
            ..self
        }
    }
}

#[derive(Debug, Default)]
pub struct UndatedRates(Mutex<Option<Import>>);

impl UndatedRates {
    pub async fn open(&self, pool: &PgPool) -> Result<Vec<Change>, ApiError> {
        let Some(id) = jobs::last_done(pool, Kind::RateImport).await? else {
            return Ok(Vec::new());
        };
        let mut connection = pool.acquire().await?;
        let rows = rate_rows::table(&mut connection).await?;
        drop(connection);
        let mut kept = self.0.lock().await;
        let import = match kept.take() {
            Some(import) if import.id == id => import,
            _ => Import::read(pool, id).await?,
        };
        let import = match import.rows.as_ref() == Some(&rows) {
            true => import,
            false => import.against(rows),
        };
        let open = import.open.clone();
        *kept = Some(import);
        Ok(open)
    }
}
