use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Cited {
    pub id: Uuid,
    pub name: String,
}

const WAITING: &str = "select j.id from jobs j join analyses a \
    on a.id::text = j.target->>'analysis_id' where a.subject_ids && \
    (array(select id from sweeps where strategy_id = $1) || \
     array(select id from runs where strategy_id = $1)) \
    and j.kind in ('analysis', 'market_read') and j.status = 'queued' \
    order by j.id for update of j";

pub async fn lock(connection: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "select id from strategies where id = $1 and owner_id = $2 and removed_at is null \
         for no key update",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(connection)
    .await?;
    Ok(found.is_some())
}

pub async fn lock_jobs(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(WAITING).bind(id).execute(connection).await?;
    Ok(())
}

pub async fn sweeps_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Cited>> {
    sqlx::query_as(
        "select w.id, coalesce(nullif(w.run_fields->>'name', ''), \
         s.name || ', version ' || w.strategy_version) as name from sweeps w \
         join strategies s on s.id = w.strategy_id where w.strategy_id = $1 \
         order by w.created_at, w.id",
    )
    .bind(id)
    .fetch_all(connection)
    .await
}

pub async fn runs_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Cited>> {
    sqlx::query_as(
        "select id, name from runs where strategy_id = $1 and kind = 'run' \
         order by created_at, id",
    )
    .bind(id)
    .fetch_all(connection)
    .await
}

pub async fn hide(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "update strategies set removed_at = $2, updated_at = $2, archived = true, \
         name = name || ' (removed ' || id::text || ')' where id = $1",
    )
    .bind(id)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
