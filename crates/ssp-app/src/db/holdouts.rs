use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct HoldoutRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub strategy_id: Uuid,
    pub from_date: Date,
    pub to_date: Date,
    pub locked_at: OffsetDateTime,
    pub spent_at: Option<OffsetDateTime>,
    pub spent_run_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct SpentDates {
    pub own: bool,
    pub by_own_strategy: Option<String>,
    pub from_date: Date,
    pub to_date: Date,
    pub id: Option<Uuid>,
    pub run_id: Option<Uuid>,
    pub run_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct LockedDates {
    pub own: bool,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub from_date: Date,
    pub to_date: Date,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Working {
    pub own: bool,
    pub strategy_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locking {
    Locked(HoldoutRow),
    HeldAlready,
    DatesSpent,
}

const DATES_SPENT_ONCE: &str = "holdouts_dates_spent_once";

macro_rules! holdout_select {
    () => {
        "select id, owner_id, strategy_id, from_date, to_date, locked_at, spent_at, spent_run_id \
         from holdouts "
    };
}

macro_rules! family_of_the_user {
    () => {
        "from strategies s join strategies f on f.id = any(strategies_spent_with(s.id)) \
         and f.owner_id = s.owner_id "
    };
}

macro_rules! locks_on_the_family {
    () => {
        concat!(
            "select f.id = s.id as own, f.id as strategy_id, f.name as strategy_name, \
             h.from_date, h.to_date ",
            family_of_the_user!(),
            "join holdouts h on h.strategy_id = f.id where s.id = $1 \
             and (f.id = s.id or f.removed_at is null) and h.spent_at is null "
        )
    };
}

pub async fn lock(
    connection: &mut PgConnection,
    owner: Uuid,
    strategy: Uuid,
    from: Date,
    to: Date,
    now: OffsetDateTime,
) -> sqlx::Result<Locking> {
    let locked = sqlx::query_as(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at) \
         values ($1, $2, $3, $4, $5, $6) on conflict (strategy_id) where spent_at is null \
         do nothing returning id, owner_id, strategy_id, from_date, to_date, locked_at, \
         spent_at, spent_run_id",
    )
    .bind(Uuid::now_v7())
    .bind(owner)
    .bind(strategy)
    .bind(from)
    .bind(to)
    .bind(now)
    .fetch_optional(connection)
    .await;
    match locked {
        Ok(Some(row)) => Ok(Locking::Locked(row)),
        Ok(None) => Ok(Locking::HeldAlready),
        Err(sqlx::Error::Database(refused)) if refused.constraint() == Some(DATES_SPENT_ONCE) => {
            Ok(Locking::DatesSpent)
        }
        Err(error) => Err(error),
    }
}

pub async fn spent_touching(
    pool: &PgPool,
    strategy: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Vec<SpentDates>> {
    sqlx::query_as(
        "select distinct h.strategy_id = s.id as own, h.from_date, h.to_date, \
         case when h.owner_id = s.owner_id then spender.name end as by_own_strategy, \
         case when h.owner_id = s.owner_id then h.id end as id, \
         case when h.owner_id = s.owner_id then r.id end as run_id, \
         case when h.owner_id = s.owner_id then r.name end as run_name \
         from strategies s join holdouts h on h.strategy_id = any(strategies_spent_with(s.id)) \
         join strategies spender on spender.id = h.strategy_id \
         left join runs r on r.id = h.spent_run_id \
         where s.id = $1 and h.spent_at is not null and h.from_date <= $3 and h.to_date >= $2 \
         order by own desc, h.from_date, h.to_date, id",
    )
    .bind(strategy)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
}

pub async fn locked_touching<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    strategy: Uuid,
    from: Date,
    to: Date,
    spending: Option<Uuid>,
) -> sqlx::Result<Option<LockedDates>> {
    sqlx::query_as(concat!(
        locks_on_the_family!(),
        "and h.from_date <= $3 and h.to_date >= $2 \
         and ($4::uuid is null or (h.locked_at, h.id) < \
         (select o.locked_at, o.id from holdouts o where o.id = $4)) \
         order by own desc, h.locked_at, h.id limit 1"
    ))
    .bind(strategy)
    .bind(from)
    .bind(to)
    .bind(spending)
    .fetch_optional(executor)
    .await
}

pub async fn locks_on(pool: &PgPool, strategy: Uuid) -> sqlx::Result<Vec<LockedDates>> {
    sqlx::query_as(concat!(
        locks_on_the_family!(),
        "order by h.locked_at, h.id"
    ))
    .bind(strategy)
    .fetch_all(pool)
    .await
}

pub async fn work_touching(
    connection: &mut PgConnection,
    strategy: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<Option<Working>> {
    sqlx::query_as(concat!(
        "select f.id = s.id as own, f.name as strategy_name ",
        family_of_the_user!(),
        "join runs r on r.strategy_id = f.id \
         where s.id = $1 and r.status in ('queued', 'running') \
         and r.date_from <= $3 and r.date_to >= $2 order by own desc, f.name limit 1"
    ))
    .bind(strategy)
    .bind(from)
    .bind(to)
    .fetch_optional(connection)
    .await
}

pub async fn latest_of(pool: &PgPool, strategy: Uuid) -> sqlx::Result<Option<HoldoutRow>> {
    sqlx::query_as(concat!(
        holdout_select!(),
        "where strategy_id = $1 order by locked_at desc, id desc limit 1"
    ))
    .bind(strategy)
    .fetch_optional(pool)
    .await
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<HoldoutRow>> {
    sqlx::query_as(concat!(holdout_select!(), "where id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn spend(
    connection: &mut PgConnection,
    id: Uuid,
    run: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let spent = sqlx::query(
        "update holdouts set spent_at = $2, spent_run_id = $3 where id = $1 and spent_at is null",
    )
    .bind(id)
    .bind(now)
    .bind(run)
    .execute(connection)
    .await?;
    Ok(spent.rows_affected() == 1)
}
