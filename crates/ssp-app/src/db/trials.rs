use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

pub const FROM_RUN: &str = "run";
pub const FROM_ADJUSTMENT: &str = "adjustment";
pub const FROM_TRIAL: &str = "sweep_trial";

#[derive(Debug, Clone, FromRow)]
pub struct FamilyTrial {
    pub trials_total: i64,
    pub run_id: Option<Uuid>,
    pub adjustment_id: Option<Uuid>,
    pub daily_path: String,
}

pub async fn record(
    connection: &mut PgConnection,
    run: Uuid,
    source: &str,
    adjustment: Option<Uuid>,
    daily_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, \
         source, run_id, sweep_id, trial_index, adjustment_id, daily_path, created_at) \
         select $1, owner_id, strategy_id, date_from, date_to, data_mode, $2, id, sweep_id, \
         trial_index, $3, $4, $5 from runs where id = $6",
    )
    .bind(id)
    .bind(source)
    .bind(adjustment)
    .bind(daily_path)
    .bind(now)
    .bind(run)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "insert into family_trial_counts (strategy_id, from_date, to_date, data_mode, owner_id, \
         trials_total, updated_at) select strategy_id, date_from, date_to, data_mode, owner_id, \
         1, $2 from runs where id = $1 on conflict (strategy_id, from_date, to_date, data_mode) \
         do update set trials_total = family_trial_counts.trials_total + 1, updated_at = $2",
    )
    .bind(run)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(id)
}

pub async fn family_count(connection: &mut PgConnection, run: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "select coalesce((select f.trials_total from family_trial_counts f join runs r \
         on r.strategy_id = f.strategy_id and r.date_from = f.from_date \
         and r.date_to = f.to_date and r.data_mode = f.data_mode where r.id = $1), 0)",
    )
    .bind(run)
    .fetch_one(connection)
    .await
}

pub async fn family_of(pool: &PgPool, run: Uuid) -> sqlx::Result<Vec<FamilyTrial>> {
    sqlx::query_as(
        "select f.trials_total, l.run_id, l.adjustment_id, l.daily_path from runs r \
         join family_trial_counts f on f.strategy_id = r.strategy_id \
         and f.from_date = r.date_from and f.to_date = r.date_to and f.data_mode = r.data_mode \
         join trial_ledger l on l.strategy_id = f.strategy_id and l.from_date = f.from_date \
         and l.to_date = f.to_date and l.data_mode = f.data_mode \
         where r.id = $1 order by l.created_at, l.id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
}
