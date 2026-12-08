use crate::clock::Clock;
use crate::db::audit::{self, AuditEvent};
use crate::db::rate_rows;
use crate::jobs::hold::Hold;
use crate::jobs::market::{self, Span};
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::runner::{Handler, Outcome};
use crate::jobs::watch::Watch;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use ssp_core::rates::files::{Digests, Folder, digests, read};
use ssp_core::rates::plan::plan;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const NOTE: &str = "imported from RBI's weekly statistics (tools/repo-rate, ENG-8)";
pub const IMPORTED: &str = "risk_free_rate_imported";
pub const FAILED: &str = "rate_import_failed";

pub struct RateImport {
    pub pool: PgPool,
    pub dir: PathBuf,
    pub clock: Arc<dyn Clock>,
}

pub fn system_event(action: &str, target_id: Option<String>, detail: Value) -> AuditEvent<'_> {
    AuditEvent {
        actor_id: None,
        actor_username: None,
        action,
        target_kind: Some("risk_free_rate"),
        target_id,
        access_email: None,
        address: None,
        detail: Some(detail),
    }
}

pub fn handler(import: Arc<RateImport>) -> Handler {
    Arc::new(move |job| {
        let import = import.clone();
        Box::pin(async move { import.attempt(&job).await })
    })
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl RateImport {
    async fn attempt(&self, job: &JobRow) -> Outcome {
        let dir = self.dir.clone();
        let folder = tokio::task::spawn_blocking(move || read(&dir)).await;
        let imported = match folder {
            Ok(Ok(folder)) => self.imported(&folder).await,
            Ok(Err(refusal)) => Err(format!("the rates folder is refused: {refusal}")),
            Err(error) => Err(text(error)),
        };
        match imported {
            Ok(summary) => {
                tracing::info!("rate_import: {} done", job.id);
                Outcome::Done(Some(summary))
            }
            Err(error) => self.failed(job.id, error).await,
        }
    }

    async fn failed(&self, job: Uuid, error: String) -> Outcome {
        tracing::warn!("rate_import: nothing entered: {error}");
        let event = system_event(FAILED, None, json!({ "job_id": job, "error": error }));
        let recorded = async {
            let mut connection = self.pool.acquire().await?;
            audit::record(&mut connection, &event, self.clock.now()).await
        };
        if let Err(unrecorded) = recorded.await {
            tracing::warn!("rate_import: the failure was not audited: {unrecorded}");
        }
        Outcome::Failed(error)
    }

    async fn imported(&self, folder: &Folder) -> Result<Value, String> {
        let now = self.clock.now();
        let mut transaction = self.pool.begin().await.map_err(text)?;
        rate_rows::lock(&mut transaction).await.map_err(text)?;
        let rows = rate_rows::table(&mut transaction).await.map_err(text)?;
        let planned = plan(&rows, &folder.files);
        let mut entered = Vec::new();
        for change in &planned.enter {
            let Some(date) = change.effective_from else {
                continue;
            };
            let id = rate_rows::insert_imported(
                &mut transaction,
                date,
                change.rate_ppb,
                NOTE,
                &change.evidence,
                now,
            )
            .await
            .map_err(text)?;
            let detail = json!({
                "effective_from": date.to_string(),
                "rate_ppb": change.rate_ppb,
                "evidence": change.evidence,
            });
            let event = system_event(IMPORTED, Some(id.to_string()), detail);
            audit::record(&mut transaction, &event, now)
                .await
                .map_err(text)?;
            entered.push((id, date, change.rate_ppb));
        }
        let rewrite = rewrite(&mut transaction, &entered, now)
            .await
            .map_err(text)?;
        transaction.commit().await.map_err(text)?;
        let newest = folder
            .files
            .observations
            .iter()
            .max_by_key(|seen| (seen.week_ended, seen.fetched_at));
        let entered: Vec<Value> = planned
            .enter
            .iter()
            .zip(&entered)
            .map(|(change, (id, _, _))| {
                let mut view = json!(change);
                view["id"] = json!(id);
                view
            })
            .collect();
        Ok(json!({
            "sha256": folder.digests,
            "newest_observation": newest,
            "entered": entered,
            "rewrite": rewrite,
            "plan": planned,
            "files": { "changes": folder.changes_text, "observations": folder.observations_text },
        }))
    }
}

async fn rewrite(
    transaction: &mut PgConnection,
    entered: &[(i64, Date, i64)],
    now: OffsetDateTime,
) -> sqlx::Result<Value> {
    let Some(from) = entered.iter().map(|(_, date, _)| *date).min() else {
        return Ok(Value::Null);
    };
    let span = Span { from, to: None };
    market::write_again(transaction, span, now).await?;
    Ok(market::target(span))
}

pub fn target(asked: Value, on_disk: &Digests) -> Value {
    let mut target = asked;
    target["sha256"] = json!(on_disk);
    target
}

pub async fn last_digests(pool: &PgPool) -> sqlx::Result<Option<Digests>> {
    let last: Option<Value> = sqlx::query_scalar(
        "select target->'sha256' from jobs where kind = $1 order by created_at desc, id desc limit 1",
    )
    .bind(Kind::RateImport.name())
    .fetch_optional(pool)
    .await?
    .flatten();
    Ok(last.and_then(|value| serde_json::from_value(value).ok()))
}

pub async fn queue_after_close(
    pool: &PgPool,
    dir: &Path,
    date: Date,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let asked = json!({ "after_close": date.to_string() });
    let queued_today: bool = sqlx::query_scalar(
        "select exists (select 1 from jobs where kind = $1 and target->>'after_close' = $2)",
    )
    .bind(Kind::RateImport.name())
    .bind(date.to_string())
    .fetch_one(pool)
    .await?;
    if queued_today || queue::has_pending(pool, Kind::RateImport).await? {
        return Ok(false);
    }
    let on_disk = digests(dir);
    if last_digests(pool).await?.as_ref() == Some(&on_disk) {
        return Ok(false);
    }
    let target = target(asked, &on_disk);
    let mut connection = pool.acquire().await?;
    queue::enqueue(&mut connection, None, Kind::RateImport, &target, now).await?;
    tracing::info!("jobs: rate_import queued after the close of {date}");
    Ok(true)
}

pub fn claimable(kind: Kind, hold: &Hold) -> bool {
    kind != Kind::RateImport || !hold.session_open()
}

pub async fn after_close(
    pool: &PgPool,
    dir: &Path,
    hold: &Hold,
    watch: &mut Watch,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    if let Some(date) = hold.closed_after_session(now)
        && watch.rates_due(date)
    {
        queue_after_close(pool, dir, date, now).await?;
    }
    Ok(())
}

pub async fn newest_fetch_read(pool: &PgPool) -> sqlx::Result<Option<OffsetDateTime>> {
    let fetched: Option<String> = sqlx::query_scalar(
        "select max(progress->'newest_observation'->>'fetched_at') from jobs \
         where kind = $1 and status = 'done'",
    )
    .bind(Kind::RateImport.name())
    .fetch_one(pool)
    .await?;
    Ok(fetched.and_then(|text| OffsetDateTime::parse(&text, &Rfc3339).ok()))
}
