use crate::jobs::queue::{self, JobRow, Kind};
use aws_lc_rs::digest::{SHA256, digest};
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

pub const FULL: &str = "full";
pub const BASE: &str = "base";
pub const FAILED: &str = "failed";

pub fn analysis_of(row: &JobRow) -> Option<Uuid> {
    if row.kind != Kind::Analysis.name() {
        return None;
    }
    row.target.0.get("analysis_id")?.as_str()?.parse().ok()
}

pub async fn mirror(
    connection: &mut PgConnection,
    analysis: Uuid,
    job: &JobRow,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let failed = job.status == FAILED;
    let summary = failed.then(|| json!({ "error": job.error }));
    sqlx::query(
        "update analyses set status = $2, summary = coalesce($3, summary), finished_at = $4 \
         where id = $1",
    )
    .bind(analysis)
    .bind(&job.status)
    .bind(summary)
    .bind(failed.then_some(now))
    .execute(connection)
    .await?;
    Ok(())
}

pub fn seed(run: Uuid, adjustment: Option<Uuid>, analysis: &str) -> u64 {
    let view = adjustment.map_or(BASE.to_string(), |id| id.to_string());
    let hashed = digest(&SHA256, format!("{run}/{view}/{analysis}").as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&hashed.as_ref()[..8]);
    u64::from_be_bytes(first)
}

pub async fn queue_full(
    connection: &mut PgConnection,
    run: Uuid,
    adjustment: Option<Uuid>,
    output_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let id = Uuid::now_v7();
    let seed = seed(run, adjustment, FULL).to_string();
    let owner: Option<Uuid> = sqlx::query_scalar(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, adjustment_id, kind, \
         automatic, parameters, seed, status, output_path, created_at) select $1, owner_id, \
         'run', array[id], $2, $3, true, '{}', $4::numeric, 'queued', $5, $6 from runs \
         where id = $7 returning owner_id",
    )
    .bind(id)
    .bind(adjustment)
    .bind(FULL)
    .bind(seed)
    .bind(output_path)
    .bind(now)
    .bind(run)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(owner) = owner else {
        return Ok(None);
    };
    let target = json!({ "analysis_id": id });
    let job = queue::enqueue(connection, Some(owner), Kind::Analysis, &target, now).await?;
    Ok(Some((id, job.id)))
}
