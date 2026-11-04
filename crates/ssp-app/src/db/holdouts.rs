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

macro_rules! holdout_select {
    () => {
        "select id, owner_id, strategy_id, from_date, to_date, locked_at, spent_at, spent_run_id \
         from holdouts "
    };
}

pub async fn lock(
    connection: &mut PgConnection,
    owner: Uuid,
    strategy: Uuid,
    from: Date,
    to: Date,
    now: OffsetDateTime,
) -> sqlx::Result<Option<HoldoutRow>> {
    sqlx::query_as(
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
    .await
}

pub async fn work_touching(
    connection: &mut PgConnection,
    strategy: Uuid,
    from: Date,
    to: Date,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from runs where strategy_id = $1 \
         and status in ('queued', 'running') and date_from <= $3 and date_to >= $2)",
    )
    .bind(strategy)
    .bind(from)
    .bind(to)
    .fetch_one(connection)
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
