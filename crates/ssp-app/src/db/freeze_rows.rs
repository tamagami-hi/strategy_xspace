use crate::db::admin_rows::RowError;
use crate::db::tables::TablesError;
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::costs::freeze::FreezeRow;
use ssp_core::tables::InstrumentKind;
use time::{Date, OffsetDateTime};

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct FreezeQuantityRow {
    pub id: i64,
    pub underlying: String,
    pub instrument_kind: String,
    pub freeze_qty: i64,
    pub effective_from: Date,
    pub source: String,
    pub verified: bool,
    pub verified_at: Option<OffsetDateTime>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFreeze<'a> {
    pub underlying: &'a str,
    pub instrument_kind: &'a str,
    pub freeze_qty: i64,
    pub effective_from: Date,
    pub source: &'a str,
    pub note: &'a str,
}

fn taken(error: sqlx::Error) -> RowError {
    match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => RowError::Taken,
        other => RowError::Database(other),
    }
}

const FREEZES: &str = "select id, underlying, instrument_kind, freeze_qty, effective_from, \
    source, verified, verified_at, note from freeze_quantities";

pub async fn freezes(pool: &PgPool) -> sqlx::Result<Vec<FreezeQuantityRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{FREEZES} order by underlying, instrument_kind, effective_from"
    )))
    .fetch_all(pool)
    .await
}

pub async fn freeze(
    connection: &mut PgConnection,
    id: i64,
) -> sqlx::Result<Option<FreezeQuantityRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{FREEZES} where id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert_freeze(
    connection: &mut PgConnection,
    freeze: &NewFreeze<'_>,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into freeze_quantities (underlying, instrument_kind, freeze_qty, effective_from, \
         source, note) values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(freeze.underlying)
    .bind(freeze.instrument_kind)
    .bind(freeze.freeze_qty)
    .bind(freeze.effective_from)
    .bind(freeze.source)
    .bind(freeze.note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change_freeze(
    connection: &mut PgConnection,
    id: i64,
    freeze: &NewFreeze<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update freeze_quantities set underlying = $2, instrument_kind = $3, freeze_qty = $4, \
         effective_from = $5, source = $6, note = $7, verified = false, verified_by = null, \
         verified_at = null where id = $1",
    )
    .bind(id)
    .bind(freeze.underlying)
    .bind(freeze.instrument_kind)
    .bind(freeze.freeze_qty)
    .bind(freeze.effective_from)
    .bind(freeze.source)
    .bind(freeze.note)
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

pub async fn freeze_rows(pool: &PgPool) -> Result<Vec<FreezeRow>, TablesError> {
    let rows = freezes(pool).await?;
    rows.into_iter()
        .map(|row| {
            let kind = InstrumentKind::from_name(&row.instrument_kind).ok_or_else(|| {
                TablesError::Unknown {
                    table: "freeze_quantities",
                    id: row.id,
                    what: "instrument kind",
                    value: row.instrument_kind.clone(),
                }
            })?;
            Ok(FreezeRow {
                id: row.id,
                underlying: row.underlying,
                instrument_kind: kind,
                freeze_qty: row.freeze_qty,
                effective_from: row.effective_from,
                verified: row.verified,
            })
        })
        .collect()
}
