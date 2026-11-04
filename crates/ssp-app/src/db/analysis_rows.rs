use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct AnalysisRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub subject_kind: String,
    pub subject_ids: Vec<Uuid>,
    pub adjustment_id: Option<Uuid>,
    pub kind: String,
    pub parameters: Json<Value>,
    pub seed: String,
    pub status: String,
    pub output_path: String,
    pub summary: Option<Json<Value>>,
}

pub struct NewAnalysis<'a> {
    pub id: Uuid,
    pub owner: Uuid,
    pub subject_kind: &'a str,
    pub subject_ids: &'a [Uuid],
    pub adjustment: Option<Uuid>,
    pub kind: &'a str,
    pub parameters: &'a Value,
    pub seed: &'a str,
    pub output_path: &'a str,
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<AnalysisRow>> {
    sqlx::query_as(
        "select id, owner_id, subject_kind, subject_ids, adjustment_id, kind, parameters, \
         seed::text as seed, status, output_path, summary from analyses where id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn unfinished_at(
    connection: &mut PgConnection,
    output_path: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "select status from analyses where output_path = $1 \
         and status in ('queued', 'claimed', 'running') limit 1",
    )
    .bind(output_path)
    .fetch_optional(connection)
    .await
}

pub async fn insert(
    connection: &mut PgConnection,
    new: &NewAnalysis<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update analyses set results_bytes = 0 where output_path = $1")
        .bind(new.output_path)
        .execute(&mut *connection)
        .await?;
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, adjustment_id, kind, \
         automatic, parameters, seed, status, output_path, created_at) values ($1, $2, $3, $4, \
         $5, $6, false, $7, $8::numeric, 'queued', $9, $10)",
    )
    .bind(new.id)
    .bind(new.owner)
    .bind(new.subject_kind)
    .bind(new.subject_ids)
    .bind(new.adjustment)
    .bind(new.kind)
    .bind(new.parameters)
    .bind(new.seed)
    .bind(new.output_path)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
