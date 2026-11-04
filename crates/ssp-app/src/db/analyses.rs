use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(FromRow)]
pub struct Intent {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub status: String,
}

pub async fn full(
    connection: &mut PgConnection,
    run: Uuid,
    adjustment: Option<Uuid>,
) -> sqlx::Result<Option<Intent>> {
    sqlx::query_as(
        "select id, owner_id, status from analyses where subject_kind = 'run' \
         and subject_ids = array[$1] and adjustment_id is not distinct from $2 \
         and kind = 'full' and automatic and owner_id = (select owner_id from runs where id = $1) \
         order by created_at, id limit 1",
    )
    .bind(run)
    .bind(adjustment)
    .fetch_optional(connection)
    .await
}

pub async fn register_full(
    connection: &mut PgConnection,
    run: Uuid,
    adjustment: Option<Uuid>,
    output_path: &str,
    seed: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Intent>> {
    sqlx::query_as(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, adjustment_id, kind, \
         automatic, parameters, seed, status, output_path, created_at) select $1, owner_id, \
         'run', array[id], $2, 'full', true, '{}', $3::numeric, 'queued', $4, $5 from runs \
         where id = $6 returning id, owner_id, status",
    )
    .bind(Uuid::now_v7())
    .bind(adjustment)
    .bind(seed)
    .bind(output_path)
    .bind(now)
    .bind(run)
    .fetch_optional(connection)
    .await
}

pub async fn register_sweep(
    connection: &mut PgConnection,
    sweep: Uuid,
    owner: Uuid,
    output_path: &str,
    seed: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Intent> {
    sqlx::query_as(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, adjustment_id, kind, \
         automatic, parameters, seed, status, output_path, created_at) values ($1, $2, 'sweep', \
         array[$3], null, 'full', true, '{}', $4::numeric, 'queued', $5, $6) \
         returning id, owner_id, status",
    )
    .bind(Uuid::now_v7())
    .bind(owner)
    .bind(sweep)
    .bind(seed)
    .bind(output_path)
    .bind(now)
    .fetch_one(connection)
    .await
}

pub async fn output_path(
    connection: &mut PgConnection,
    analysis: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("select output_path from analyses where id = $1")
        .bind(analysis)
        .fetch_optional(connection)
        .await
}

pub async fn job(connection: &mut PgConnection, intent: &Intent) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "select id from jobs where kind = 'analysis' and owner_id = $1 \
         and target->>'analysis_id' = $2 order by created_at, id limit 1",
    )
    .bind(intent.owner_id)
    .bind(intent.id.to_string())
    .fetch_optional(connection)
    .await
}

pub async fn pending(connection: &mut PgConnection) -> sqlx::Result<Vec<Intent>> {
    sqlx::query_as(
        "select a.id, a.owner_id, a.status from analyses a where a.automatic \
         and a.kind = 'full' and a.status = 'queued' and not exists (select 1 from jobs j \
         where j.kind = 'analysis' and j.owner_id = a.owner_id \
         and j.target->>'analysis_id' = a.id::text) order by a.created_at, a.id",
    )
    .fetch_all(connection)
    .await
}
