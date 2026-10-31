use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct UsageRow {
    pub id: Uuid,
    pub username: String,
    pub last_login_at: Option<OffsetDateTime>,
    pub storage_bytes: i64,
    pub runs: i64,
    pub sweeps: i64,
    pub analyses: i64,
    pub running_jobs: i64,
}

pub async fn usage(pool: &PgPool) -> sqlx::Result<Vec<UsageRow>> {
    sqlx::query_as(
        "select u.id, u.username, u.last_login_at, \
         coalesce((select sum(r.results_bytes) from runs r where r.owner_id = u.id), 0)::bigint \
           as storage_bytes, \
         (select count(*) from runs r where r.owner_id = u.id and r.kind = 'run') as runs, \
         (select count(*) from sweeps s where s.owner_id = u.id) as sweeps, \
         (select count(*) from analyses a where a.owner_id = u.id) as analyses, \
         (select count(*) from jobs j where j.owner_id = u.id \
          and j.status in ('claimed', 'running')) as running_jobs \
         from users u order by u.created_at, u.id",
    )
    .fetch_all(pool)
    .await
}
