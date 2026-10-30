use crate::db::caller::{self, Caller};
use crate::db::page::{Cursor, Page, PageRequest};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct ShareRow {
    pub grantee_id: Uuid,
    pub grantee_username: String,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct SharedRun {
    pub share_id: Uuid,
    pub run_id: Uuid,
    pub name: String,
    pub owner_username: String,
    pub strategy_name: String,
    pub shared_at: OffsetDateTime,
    pub metrics: Option<Json<Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shared {
    Created(ShareRow),
    Existing(ShareRow),
}

#[derive(Debug, thiserror::Error)]
pub enum ShareError {
    #[error("no run of the caller's has that id")]
    NotFound,
    #[error("no active account has that username")]
    NoSuchUser,
    #[error("a run is its owner's already")]
    Own,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn share(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
    grantee_username: &str,
    now: OffsetDateTime,
) -> Result<Shared, ShareError> {
    if !caller::owns_run(pool, caller, run_id).await? {
        return Err(ShareError::NotFound);
    }
    let grantee: Option<(Uuid, String)> =
        sqlx::query_as("select id, username from users where username = $1 and active")
            .bind(grantee_username.trim().to_lowercase())
            .fetch_optional(pool)
            .await?;
    let Some((grantee_id, grantee_username)) = grantee else {
        return Err(ShareError::NoSuchUser);
    };
    if grantee_id == caller.id {
        return Err(ShareError::Own);
    }
    let inserted: Option<OffsetDateTime> = sqlx::query_scalar(
        "insert into shares (id, run_id, owner_id, grantee_id, created_at) \
         values ($1, $2, $3, $4, $5) on conflict (run_id, grantee_id) do nothing \
         returning created_at",
    )
    .bind(Uuid::now_v7())
    .bind(run_id)
    .bind(caller.id)
    .bind(grantee_id)
    .bind(now)
    .fetch_optional(pool)
    .await?;
    let row = |created_at| ShareRow {
        grantee_id,
        grantee_username: grantee_username.clone(),
        created_at,
    };
    match inserted {
        Some(created_at) => Ok(Shared::Created(row(created_at))),
        None => {
            let created_at = sqlx::query_scalar(
                "select created_at from shares where run_id = $1 and grantee_id = $2",
            )
            .bind(run_id)
            .bind(grantee_id)
            .fetch_one(pool)
            .await?;
            Ok(Shared::Existing(row(created_at)))
        }
    }
}

pub async fn list(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
) -> sqlx::Result<Option<Vec<ShareRow>>> {
    if !caller::owns_run(pool, caller, run_id).await? {
        return Ok(None);
    }
    let rows = sqlx::query_as(
        "select s.grantee_id, u.username as grantee_username, s.created_at from shares s \
         join users u on u.id = s.grantee_id where s.run_id = $1 order by s.created_at, s.id",
    )
    .bind(run_id)
    .fetch_all(pool)
    .await?;
    Ok(Some(rows))
}

pub async fn withdraw(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
    grantee_id: Uuid,
) -> sqlx::Result<bool> {
    let withdrawn =
        sqlx::query("delete from shares where run_id = $1 and grantee_id = $2 and owner_id = $3")
            .bind(run_id)
            .bind(grantee_id)
            .bind(caller.id)
            .execute(pool)
            .await?;
    Ok(withdrawn.rows_affected() == 1)
}

pub async fn shared_with(
    pool: &PgPool,
    caller: &Caller,
    request: &PageRequest,
) -> sqlx::Result<Page<SharedRun>> {
    let (after_at, after_id) = request.after();
    let rows: Vec<SharedRun> = sqlx::query_as(
        "select s.id as share_id, r.id as run_id, r.name, o.username as owner_username, \
         st.name as strategy_name, s.created_at as shared_at, r.metrics from shares s \
         join runs r on r.id = s.run_id join users o on o.id = s.owner_id \
         join strategies st on st.id = r.strategy_id \
         where s.grantee_id = $1 and (s.created_at, s.id) > ($2, $3) \
         order by s.created_at, s.id limit $4",
    )
    .bind(caller.id)
    .bind(after_at)
    .bind(after_id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar("select count(*) from shares where grantee_id = $1")
        .bind(caller.id)
        .fetch_one(pool)
        .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.shared_at,
        id: row.share_id,
    }))
}
