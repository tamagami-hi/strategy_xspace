use crate::db::admin_rows::RowError;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct AdjustmentRow {
    pub id: Uuid,
    pub settings: Json<Value>,
    pub special_sessions: String,
    pub created_at: OffsetDateTime,
    pub created_by_username: String,
    pub metrics: Json<Value>,
    pub analysis_id: Option<Uuid>,
    pub analysis_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewAdjustment<'a> {
    pub id: Uuid,
    pub run: Uuid,
    pub owner: Uuid,
    pub settings: &'a Value,
    pub special_sessions: &'a str,
    pub hash: &'a [u8],
    pub trial: Uuid,
    pub metrics: &'a Value,
}

macro_rules! adjustment_select {
    () => {
        "select a.id, a.settings, a.special_sessions, a.created_at, u.username as created_by_username, a.metrics, \
         a.analysis_id, an.status as analysis_status from run_adjustments a \
         join users u on u.id = a.created_by left join analyses an on an.id = a.analysis_id"
    };
}

pub async fn by_hash<'e>(
    executor: impl PgExecutor<'e>,
    run: Uuid,
    hash: &[u8],
) -> sqlx::Result<Option<AdjustmentRow>> {
    sqlx::query_as(concat!(
        adjustment_select!(),
        " where a.run_id = $1 and a.settings_hash = $2"
    ))
    .bind(run)
    .bind(hash)
    .fetch_optional(executor)
    .await
}

pub async fn list(pool: &PgPool, run: Uuid) -> sqlx::Result<Vec<AdjustmentRow>> {
    sqlx::query_as(concat!(
        adjustment_select!(),
        " where a.run_id = $1 order by a.created_at, a.id"
    ))
    .bind(run)
    .fetch_all(pool)
    .await
}

pub async fn insert(
    connection: &mut PgConnection,
    adjustment: &NewAdjustment<'_>,
    now: OffsetDateTime,
) -> Result<(), RowError> {
    let inserted = sqlx::query(
        "insert into run_adjustments (id, run_id, owner_id, created_by, created_at, settings, \
         settings_hash, trial_id, metrics, special_sessions) \
         values ($1, $2, $3, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(adjustment.id)
    .bind(adjustment.run)
    .bind(adjustment.owner)
    .bind(now)
    .bind(adjustment.settings)
    .bind(adjustment.hash)
    .bind(adjustment.trial)
    .bind(adjustment.metrics)
    .bind(adjustment.special_sessions)
    .execute(connection)
    .await;
    match inserted {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Err(RowError::Taken),
        other => Ok(other.map(|_| ())?),
    }
}

pub async fn set_analysis(
    connection: &mut PgConnection,
    id: Uuid,
    analysis: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("update run_adjustments set analysis_id = $2 where id = $1")
        .bind(id)
        .bind(analysis)
        .execute(connection)
        .await?;
    Ok(())
}
