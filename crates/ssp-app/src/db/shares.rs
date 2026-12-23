use crate::db::caller::{self, Caller};
use crate::db::notifications::Party;
use crate::db::page::{Cursor, Order, Page, PageRequest};
use crate::db::share_events::{
    self, RUN_SHARED, SHARE_STOPPED, ShareEvent, Subject, Target, actor,
};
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
    let mut transaction = pool.begin().await?;
    let run_name: Option<String> =
        sqlx::query_scalar("select name from runs where id = $1 and owner_id = $2")
            .bind(run_id)
            .bind(caller.id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some(run_name) = run_name else {
        return Err(ShareError::NotFound);
    };
    let grantee: Option<(Uuid, String)> =
        sqlx::query_as("select id, username from users where username = $1 and active")
            .bind(grantee_username.trim().to_lowercase())
            .fetch_optional(&mut *transaction)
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
    .fetch_optional(&mut *transaction)
    .await?;
    let row = |created_at| ShareRow {
        grantee_id,
        grantee_username: grantee_username.clone(),
        created_at,
    };
    let shared = match inserted {
        Some(created_at) => {
            let event = ShareEvent {
                kind: RUN_SHARED,
                owner: actor(caller),
                receiver: Party {
                    id: grantee_id,
                    username: &grantee_username,
                },
                subject: run_subject(run_id, &run_name),
                target: run_target(run_id),
                copied_version: None,
            };
            share_events::record(&mut transaction, caller, &event, now).await?;
            Shared::Created(row(created_at))
        }
        None => {
            let created_at = sqlx::query_scalar(
                "select created_at from shares where run_id = $1 and grantee_id = $2",
            )
            .bind(run_id)
            .bind(grantee_id)
            .fetch_one(&mut *transaction)
            .await?;
            Shared::Existing(row(created_at))
        }
    };
    transaction.commit().await?;
    Ok(shared)
}

fn run_subject(id: Uuid, name: &str) -> Subject<'_> {
    Subject {
        kind: "run",
        id,
        name,
    }
}

fn run_target(id: Uuid) -> Target<'static> {
    Target { kind: "run", id }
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

#[derive(Debug, FromRow)]
struct Stopped {
    run_name: String,
    owner_id: Uuid,
    owner_username: String,
    grantee_username: String,
}

async fn stop(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
    grantee_id: Uuid,
    owner: Option<Uuid>,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let mut transaction = pool.begin().await?;
    let stopped: Option<Stopped> = sqlx::query_as(
        "delete from shares s using runs r, users o, users g \
         where s.run_id = $1 and s.grantee_id = $2 and ($3::uuid is null or s.owner_id = $3) \
         and r.id = s.run_id and o.id = s.owner_id and g.id = s.grantee_id \
         returning r.name as run_name, s.owner_id, o.username as owner_username, \
         g.username as grantee_username",
    )
    .bind(run_id)
    .bind(grantee_id)
    .bind(owner)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(stopped) = stopped else {
        return Ok(false);
    };
    let event = ShareEvent {
        kind: SHARE_STOPPED,
        owner: Party {
            id: stopped.owner_id,
            username: &stopped.owner_username,
        },
        receiver: Party {
            id: grantee_id,
            username: &stopped.grantee_username,
        },
        subject: run_subject(run_id, &stopped.run_name),
        target: run_target(run_id),
        copied_version: None,
    };
    share_events::record(&mut transaction, caller, &event, now).await?;
    transaction.commit().await?;
    Ok(true)
}

pub async fn withdraw(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
    grantee_id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    stop(pool, caller, run_id, grantee_id, Some(caller.id), now).await
}

pub async fn stop_any(
    pool: &PgPool,
    caller: &Caller,
    run_id: Uuid,
    grantee_id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    stop(pool, caller, run_id, grantee_id, None, now).await
}

macro_rules! shared_with {
    () => {
        "select s.id as share_id, r.id as run_id, r.name, o.username as owner_username, \
         st.name as strategy_name, s.created_at as shared_at, r.metrics from shares s \
         join runs r on r.id = s.run_id join users o on o.id = s.owner_id \
         join strategies st on st.id = r.strategy_id where s.grantee_id = $1"
    };
}

const OLDEST_FIRST: &str = concat!(
    shared_with!(),
    " and ($2::timestamptz is null or (s.created_at, s.id) > ($2, $3::uuid)) \
     order by s.created_at, s.id limit $4"
);

const NEWEST_FIRST: &str = concat!(
    shared_with!(),
    " and ($2::timestamptz is null or (s.created_at, s.id) < ($2, $3::uuid)) \
     order by s.created_at desc, s.id desc limit $4"
);

pub async fn shared_with(
    pool: &PgPool,
    caller: &Caller,
    order: Order,
    request: &PageRequest,
) -> sqlx::Result<Page<SharedRun>> {
    let rows: Vec<SharedRun> = sqlx::query_as(order.either(OLDEST_FIRST, NEWEST_FIRST))
        .bind(caller.id)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar("select count(*) from shares where grantee_id = $1")
        .bind(caller.id)
        .fetch_one(pool)
        .await?;
    let page = Page::from_rows(rows, request, total, |row| Cursor {
        at: row.shared_at,
        id: row.share_id,
    });
    Ok(order.tagged(page))
}
