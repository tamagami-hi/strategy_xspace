use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::db::audit;
use crate::db::lot_refresh::{self, system_event};
use crate::jobs::lot_master::read_master;
use crate::jobs::lot_plan::planned;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use time::macros::format_description;
use time::{Date, OffsetDateTime};
use tokio::io::AsyncWriteExt;

pub const FILE_NAME: &str = "api-scrip-master-detailed.csv";
pub const DOWNLOAD: &str = "lot-master.csv";
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const CONNECT_WITHIN: Duration = Duration::from_secs(30);
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(600);
const TRY_AGAIN_AFTER: time::Duration = time::Duration::minutes(30);
const MOST_TRIES: i64 = 5;

pub struct LotRefresh {
    pub pool: PgPool,
    pub url: String,
    pub app_data: PathBuf,
    pub catalogues: Arc<Catalogues>,
    pub sources: Sources,
    pub clock: Arc<dyn Clock>,
}

struct RemovedAtEnd(PathBuf);

impl Drop for RemovedAtEnd {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("lot_refresh: {} stayed: {error}", self.0.display());
        }
    }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn file_date(job: &JobRow) -> Result<Date, String> {
    let named = job.target.0["after_close"]
        .as_str()
        .ok_or("the job names no close")?;
    Date::parse(named, format_description!("[year]-[month]-[day]")).map_err(text)
}

pub async fn download(url: &str, path: &Path, most_bytes: u64) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_WITHIN)
        .timeout(DOWNLOAD_WITHIN)
        .build()
        .map_err(text)?;
    let response = client.get(url).send().await.map_err(text)?;
    let mut response = response.error_for_status().map_err(text)?;
    let mut file = tokio::fs::File::create(path).await.map_err(text)?;
    let mut written = 0;
    while let Some(chunk) = response.chunk().await.map_err(text)? {
        written += chunk.len() as u64;
        if written > most_bytes {
            return Err(format!("the file passed {most_bytes} bytes"));
        }
        file.write_all(&chunk).await.map_err(text)?;
    }
    file.flush().await.map_err(text)
}

pub fn handler(refresh: Arc<LotRefresh>) -> Handler {
    Arc::new(move |job| {
        let refresh = refresh.clone();
        Box::pin(async move { refresh.attempt(&job).await })
    })
}

impl LotRefresh {
    async fn attempt(&self, job: &JobRow) -> Outcome {
        let folder = self.app_data.join("tmp");
        if let Err(error) = fs::create_dir_all(&folder) {
            return self.failed(format!("{}: {error}", folder.display())).await;
        }
        let file = RemovedAtEnd(folder.join(DOWNLOAD));
        match self.refreshed(job, &file.0).await {
            Ok(summary) => Outcome::Done(Some(summary)),
            Err(error) => self.failed(error).await,
        }
    }

    async fn failed(&self, error: String) -> Outcome {
        tracing::warn!("lot_refresh: nothing changed: {error}");
        let event = system_event("lot_refresh_failed", json!({ "error": error }));
        let recorded = async {
            let mut connection = self.pool.acquire().await?;
            audit::record(&mut connection, &event, self.clock.now()).await
        };
        if let Err(unrecorded) = recorded.await {
            tracing::warn!("lot_refresh: the failure was not audited: {unrecorded}");
        }
        Outcome::Failed(error)
    }

    async fn refreshed(&self, job: &JobRow, path: &Path) -> Result<Value, String> {
        let date = file_date(job)?;
        download(&self.url, path, MAX_FILE_BYTES).await?;
        let opened = path.to_path_buf();
        let master = tokio::task::spawn_blocking(move || {
            let file = File::open(opened).map_err(text)?;
            read_master(BufReader::new(file)).map_err(text)
        })
        .await
        .map_err(text)??;
        let now = self.clock.now();
        let source = format!("dhan {FILE_NAME} {date}");
        let mut transaction = self.pool.begin().await.map_err(text)?;
        let rows = lot_refresh::locked_rows(&mut transaction)
            .await
            .map_err(text)?;
        let plan = planned(&rows, &master, date);
        let summary = lot_refresh::apply(&mut transaction, &plan, &source, date, now)
            .await
            .map_err(text)?;
        transaction.commit().await.map_err(text)?;
        if let Err(error) = self
            .catalogues
            .rebuild(&self.pool, &self.sources, now)
            .await
        {
            tracing::warn!("lot_refresh: the catalogue was not rebuilt: {error}");
        }
        Ok(summary)
    }
}

#[derive(FromRow)]
struct Tried {
    tries: i64,
    settled: bool,
    last: Option<OffsetDateTime>,
}

impl Tried {
    fn due(&self, now: OffsetDateTime) -> bool {
        let waited = |last: OffsetDateTime| now - last >= TRY_AGAIN_AFTER;
        self.tries == 0
            || (!self.settled && self.tries < MOST_TRIES && self.last.is_some_and(waited))
    }
}

pub async fn queue_after_close(pool: &PgPool, date: Date, now: OffsetDateTime) -> sqlx::Result<()> {
    let mut transaction = pool.begin().await?;
    let target = json!({ "after_close": date.to_string() });
    let tried: Tried = sqlx::query_as(
        "select count(*) as tries, coalesce(bool_or(status <> 'failed'), false) as settled, \
         max(finished_at) as last from jobs where kind = $1 and target = $2",
    )
    .bind(Kind::LotRefresh.name())
    .bind(&target)
    .fetch_one(&mut *transaction)
    .await?;
    if tried.due(now) {
        queue::enqueue(&mut transaction, None, Kind::LotRefresh, &target, now).await?;
        tracing::info!("jobs: lot_refresh queued after the close of {date}");
    }
    transaction.commit().await
}
