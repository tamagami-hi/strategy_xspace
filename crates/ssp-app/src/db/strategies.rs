pub mod copies;

use crate::db::admin_rows::RowError;
use crate::db::page::{Cursor, Order, Page, PageRequest};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

pub const NAME_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct StrategyRow {
    pub id: Uuid,
    pub owner_username: String,
    pub name: String,
    pub description: Option<String>,
    pub latest_version: i32,
    pub archived: bool,
    pub copied_from_strategy_id: Option<Uuid>,
    pub copied_from_version: Option<i32>,
    pub copied_from_owner: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub runs: i64,
    pub underlyings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct VersionNamed {
    pub version: i32,
    pub created_at: OffsetDateTime,
    pub underlying: Option<String>,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct VersionRow {
    pub version: i32,
    pub spec: Json<Value>,
    pub schema_version: i32,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewStrategy<'a> {
    pub owner: Uuid,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub spec: &'a Value,
    pub schema_version: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Change<'a> {
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deleted {
    Gone,
    NotFound,
    Cited,
}

macro_rules! traded {
    () => {
        "coalesce(v.spec -> 'underlying' ->> 'name', v.spec -> 'underlying' ->> 'symbol')"
    };
}

macro_rules! strategy_select {
    () => {
        concat!(
            "select s.id, o.username as owner_username, s.name, s.description, s.latest_version, \
             s.archived, s.copied_from_strategy_id, s.copied_from_version, \
             (select u.username from strategies c join users u on u.id = c.owner_id \
              where c.id = s.copied_from_strategy_id) as copied_from_owner, \
             s.created_at, s.updated_at, \
             (select count(*) from runs r where r.strategy_id = s.id and r.kind = 'run') as runs, \
             array(select distinct ",
            traded!(),
            " from strategy_versions v where v.strategy_id = s.id and ",
            traded!(),
            " is not null order by 1) as underlyings \
             from strategies s join users o on o.id = s.owner_id"
        )
    };
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<StrategyRow>> {
    sqlx::query_as(concat!(
        strategy_select!(),
        " where s.id = $1 and s.removed_at is null"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn still_there(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "select id from strategies where id = $1 and removed_at is null for share",
    )
    .bind(id)
    .fetch_optional(connection)
    .await?;
    Ok(found.is_some())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Listed<'a> {
    pub with_archived: bool,
    pub named: Option<&'a str>,
}

macro_rules! listed_strategies {
    () => {
        " where s.owner_id = $1 and s.removed_at is null and ($2 or not s.archived) \
         and ($3::text is null or strpos(lower(s.name), lower($3)) > 0)"
    };
}

const OLDEST_FIRST: &str = concat!(
    strategy_select!(),
    listed_strategies!(),
    " and ($4::timestamptz is null or (s.created_at, s.id) > ($4, $5::uuid)) \
     order by s.created_at, s.id limit $6"
);

const NEWEST_FIRST: &str = concat!(
    strategy_select!(),
    listed_strategies!(),
    " and ($4::timestamptz is null or (s.created_at, s.id) < ($4, $5::uuid)) \
     order by s.created_at desc, s.id desc limit $6"
);

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    listed: Listed<'_>,
    order: Order,
    request: &PageRequest,
) -> sqlx::Result<Page<StrategyRow>> {
    let rows: Vec<StrategyRow> = sqlx::query_as(order.either(OLDEST_FIRST, NEWEST_FIRST))
        .bind(owner)
        .bind(listed.with_archived)
        .bind(listed.named)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from strategies s",
        listed_strategies!()
    ))
    .bind(owner)
    .bind(listed.with_archived)
    .bind(listed.named)
    .fetch_one(pool)
    .await?;
    let page = Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    });
    Ok(order.tagged(page))
}

pub async fn versions(pool: &PgPool, id: Uuid) -> sqlx::Result<Vec<VersionNamed>> {
    sqlx::query_as(concat!(
        "select v.version, v.created_at, ",
        traded!(),
        " as underlying from strategy_versions v where v.strategy_id = $1 order by v.version"
    ))
    .bind(id)
    .fetch_all(pool)
    .await
}

pub async fn version(pool: &PgPool, id: Uuid, version: i32) -> sqlx::Result<Option<VersionRow>> {
    sqlx::query_as(
        "select version, spec, schema_version, created_at from strategy_versions \
         where strategy_id = $1 and version = $2",
    )
    .bind(id)
    .bind(version)
    .fetch_optional(pool)
    .await
}

async fn insert_version(
    connection: &mut PgConnection,
    id: Uuid,
    version: i32,
    strategy: &NewStrategy<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_at, created_by, \
         spec, schema_version) values ($1, $2, $3, $4, $3, $5, $6)",
    )
    .bind(id)
    .bind(version)
    .bind(strategy.owner)
    .bind(now)
    .bind(strategy.spec)
    .bind(strategy.schema_version)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn create(
    connection: &mut PgConnection,
    strategy: &NewStrategy<'_>,
    now: OffsetDateTime,
) -> Result<Uuid, RowError> {
    let id = Uuid::now_v7();
    let inserted = sqlx::query(
        "insert into strategies (id, owner_id, name, description, latest_version, archived, \
         created_at, updated_at) values ($1, $2, $3, $4, 1, false, $5, $5)",
    )
    .bind(id)
    .bind(strategy.owner)
    .bind(strategy.name)
    .bind(strategy.description)
    .bind(now)
    .execute(&mut *connection)
    .await;
    match inserted {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(RowError::Taken);
        }
        other => other?,
    };
    insert_version(connection, id, 1, strategy, now).await?;
    Ok(id)
}

pub async fn add_version(
    connection: &mut PgConnection,
    id: Uuid,
    strategy: &NewStrategy<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<Option<i32>> {
    let latest: Option<i32> = sqlx::query_scalar(
        "select latest_version from strategies where id = $1 and owner_id = $2 \
         and removed_at is null for update",
    )
    .bind(id)
    .bind(strategy.owner)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(version) = latest.map(|latest| latest + 1) else {
        return Ok(None);
    };
    insert_version(connection, id, version, strategy, now).await?;
    sqlx::query("update strategies set latest_version = $2, updated_at = $3 where id = $1")
        .bind(id)
        .bind(version)
        .bind(now)
        .execute(connection)
        .await?;
    Ok(Some(version))
}

pub async fn change(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    change: &Change<'_>,
    now: OffsetDateTime,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update strategies set name = coalesce($3, name), description = coalesce($4, description), \
         archived = coalesce($5, archived), updated_at = $6 where id = $1 and owner_id = $2 \
         and removed_at is null",
    )
    .bind(id)
    .bind(owner)
    .bind(change.name)
    .bind(change.description)
    .bind(change.archived)
    .bind(now)
    .execute(connection)
    .await;
    match changed {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Err(RowError::Taken),
        other => Ok(other?.rows_affected() == 1),
    }
}

pub async fn delete(connection: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<Deleted> {
    let owned: bool = sqlx::query_scalar(
        "select exists (select 1 from strategies where id = $1 and owner_id = $2 \
         and removed_at is null)",
    )
    .bind(id)
    .bind(owner)
    .fetch_one(&mut *connection)
    .await?;
    if !owned {
        return Ok(Deleted::NotFound);
    }
    let cited: bool = sqlx::query_scalar(
        "select exists (select 1 from runs where strategy_id = $1) \
         or exists (select 1 from sweeps where strategy_id = $1) \
         or exists (select 1 from trial_ledger where strategy_id = $1) \
         or exists (select 1 from holdouts where strategy_id = $1) \
         or exists (select 1 from family_trial_counts where strategy_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *connection)
    .await?;
    if cited {
        return Ok(Deleted::Cited);
    }
    sqlx::query("delete from strategy_versions where strategy_id = $1")
        .bind(id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("delete from strategies where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(Deleted::Gone)
}
