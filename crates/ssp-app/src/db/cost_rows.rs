use crate::db::admin_rows::RowError;
use crate::db::settings::CHARGES_LOOKED_AT;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::{Date, OffsetDateTime, Time};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostTable {
    LotSizes,
    ChargeRates,
    MarketSessions,
    FreezeQuantities,
}

impl CostTable {
    pub fn name(self) -> &'static str {
        match self {
            Self::LotSizes => "lot_sizes",
            Self::ChargeRates => "charge_rates",
            Self::MarketSessions => "market_sessions",
            Self::FreezeQuantities => "freeze_quantities",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct LotRow {
    pub id: i64,
    pub underlying: String,
    pub instrument_kind: String,
    pub lot_size: i32,
    pub first_expiry: Date,
    pub source: String,
    pub verified: bool,
    pub verified_at: Option<OffsetDateTime>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLot<'a> {
    pub underlying: &'a str,
    pub instrument_kind: &'a str,
    pub lot_size: i32,
    pub first_expiry: Date,
    pub source: &'a str,
    pub note: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct ChargeRateRow {
    pub id: i64,
    pub exchange: String,
    pub instrument_kind: String,
    pub component: String,
    pub side: String,
    pub basis: String,
    pub rate_ppb: i64,
    pub applies_to: Option<Vec<String>>,
    pub effective_from: Date,
    pub source: String,
    pub verified: bool,
    pub verified_at: Option<OffsetDateTime>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCharge<'a> {
    pub exchange: &'a str,
    pub instrument_kind: &'a str,
    pub component: &'a str,
    pub side: &'a str,
    pub basis: &'a str,
    pub rate_ppb: i64,
    pub applies_to: Option<Vec<String>>,
    pub effective_from: Date,
    pub source: &'a str,
    pub note: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct MarketSessionRow {
    pub id: i64,
    pub exchange: String,
    pub segment: String,
    pub open: Time,
    pub close: Time,
    pub expiring_index_close: Option<Time>,
    pub effective_from: Date,
    pub source: String,
    pub verified: bool,
    pub verified_at: Option<OffsetDateTime>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMarketSession<'a> {
    pub exchange: &'a str,
    pub segment: &'a str,
    pub open: Time,
    pub close: Time,
    pub expiring_index_close: Option<Time>,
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

const LOTS: &str = "select id, underlying, instrument_kind, lot_size, first_expiry, source, \
    verified, verified_at, note from lot_sizes";

pub async fn lots(pool: &PgPool) -> sqlx::Result<Vec<LotRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{LOTS} order by underlying, instrument_kind, first_expiry"
    )))
    .fetch_all(pool)
    .await
}

pub async fn lot(connection: &mut PgConnection, id: i64) -> sqlx::Result<Option<LotRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{LOTS} where id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert_lot(connection: &mut PgConnection, lot: &NewLot<'_>) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, note) \
         values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(lot.underlying)
    .bind(lot.instrument_kind)
    .bind(lot.lot_size)
    .bind(lot.first_expiry)
    .bind(lot.source)
    .bind(lot.note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change_lot(
    connection: &mut PgConnection,
    id: i64,
    lot: &NewLot<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update lot_sizes set underlying = $2, instrument_kind = $3, lot_size = $4, \
         first_expiry = $5, source = $6, note = $7, verified = false, verified_by = null, \
         verified_at = null where id = $1",
    )
    .bind(id)
    .bind(lot.underlying)
    .bind(lot.instrument_kind)
    .bind(lot.lot_size)
    .bind(lot.first_expiry)
    .bind(lot.source)
    .bind(lot.note)
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

const CHARGES: &str = "select id, exchange, instrument_kind, component, side, basis, rate_ppb, \
    applies_to, effective_from, source, verified, verified_at, note from charge_rates";

pub async fn charges(pool: &PgPool) -> sqlx::Result<Vec<ChargeRateRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{CHARGES} order by exchange, instrument_kind, component, side, effective_from"
    )))
    .fetch_all(pool)
    .await
}

pub async fn exchanges_to_look_at<'e>(
    executor: impl PgExecutor<'e>,
    (from, to): (Date, Date),
) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "select c.exchange from charge_rates c group by c.exchange \
         having not bool_or(c.effective_from between $1 and $2) \
         and not exists (select 1 from settings s where s.key = $3 || c.exchange \
         and s.value = to_jsonb($1::date::text)) order by c.exchange desc",
    )
    .bind(from)
    .bind(to)
    .bind(CHARGES_LOOKED_AT)
    .fetch_all(executor)
    .await
}

pub async fn charge(connection: &mut PgConnection, id: i64) -> sqlx::Result<Option<ChargeRateRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{CHARGES} where id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert_charge(
    connection: &mut PgConnection,
    charge: &NewCharge<'_>,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, \
         applies_to, effective_from, source, note) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning id",
    )
    .bind(charge.exchange)
    .bind(charge.instrument_kind)
    .bind(charge.component)
    .bind(charge.side)
    .bind(charge.basis)
    .bind(charge.rate_ppb)
    .bind(&charge.applies_to)
    .bind(charge.effective_from)
    .bind(charge.source)
    .bind(charge.note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change_charge(
    connection: &mut PgConnection,
    id: i64,
    charge: &NewCharge<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update charge_rates set exchange = $2, instrument_kind = $3, component = $4, side = $5, \
         basis = $6, rate_ppb = $7, applies_to = $8, effective_from = $9, source = $10, \
         note = $11, verified = false, verified_by = null, verified_at = null where id = $1",
    )
    .bind(id)
    .bind(charge.exchange)
    .bind(charge.instrument_kind)
    .bind(charge.component)
    .bind(charge.side)
    .bind(charge.basis)
    .bind(charge.rate_ppb)
    .bind(&charge.applies_to)
    .bind(charge.effective_from)
    .bind(charge.source)
    .bind(charge.note)
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

const SESSIONS: &str = "select id, exchange, segment, open, close, expiring_index_close, \
    effective_from, source, verified, verified_at, note from market_sessions";

pub async fn sessions(pool: &PgPool) -> sqlx::Result<Vec<MarketSessionRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SESSIONS} order by exchange, segment, effective_from"
    )))
    .fetch_all(pool)
    .await
}

pub async fn session(
    connection: &mut PgConnection,
    id: i64,
) -> sqlx::Result<Option<MarketSessionRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SESSIONS} where id = $1")))
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn insert_session(
    connection: &mut PgConnection,
    session: &NewMarketSession<'_>,
) -> Result<i64, RowError> {
    sqlx::query_scalar(
        "insert into market_sessions (exchange, segment, open, close, expiring_index_close, \
         effective_from, source, note) values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
    )
    .bind(session.exchange)
    .bind(session.segment)
    .bind(session.open)
    .bind(session.close)
    .bind(session.expiring_index_close)
    .bind(session.effective_from)
    .bind(session.source)
    .bind(session.note)
    .fetch_one(connection)
    .await
    .map_err(taken)
}

pub async fn change_session(
    connection: &mut PgConnection,
    id: i64,
    session: &NewMarketSession<'_>,
) -> Result<bool, RowError> {
    let changed = sqlx::query(
        "update market_sessions set exchange = $2, segment = $3, open = $4, close = $5, \
         expiring_index_close = $6, effective_from = $7, source = $8, note = $9, \
         verified = false, verified_by = null, verified_at = null where id = $1",
    )
    .bind(id)
    .bind(session.exchange)
    .bind(session.segment)
    .bind(session.open)
    .bind(session.close)
    .bind(session.expiring_index_close)
    .bind(session.effective_from)
    .bind(session.source)
    .bind(session.note)
    .execute(connection)
    .await
    .map_err(taken)?;
    Ok(changed.rows_affected() == 1)
}

pub async fn verify(
    connection: &mut PgConnection,
    table: CostTable,
    id: i64,
    by: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let verified = sqlx::query(sqlx::AssertSqlSafe(format!(
        "update {} set verified = true, verified_by = $2, verified_at = $3 where id = $1",
        table.name()
    )))
    .bind(id)
    .bind(by)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(verified.rows_affected() == 1)
}
