use sqlx::{PgExecutor, PgPool};
use ssp_core::exchange::Exchange;
use ssp_core::tables::{
    BrokeragePlanRow, ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, DayKind, HolidayRow,
    InstrumentKind, LotSizeRow, RiskFreeRateRow, Segment, SessionRow,
};
use time::{Date, Time};

#[derive(Debug, thiserror::Error)]
pub enum TablesError {
    #[error("{table} row {id} names {value:?}, which is no {what}")]
    Unknown {
        table: &'static str,
        id: i64,
        what: &'static str,
        value: String,
    },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

fn exchange(table: &'static str, id: i64, value: String) -> Result<Exchange, TablesError> {
    Exchange::from_name(&value).ok_or(TablesError::Unknown {
        table,
        id,
        what: "exchange",
        value,
    })
}

type SessionColumns = (i64, String, String, Time, Time, Option<Time>, Date, bool);
type SpecialColumns = (i64, String, String, Time, Time, Date);

fn segment(table: &'static str, id: i64, value: String) -> Result<Segment, TablesError> {
    Segment::from_name(&value).ok_or(TablesError::Unknown {
        table,
        id,
        what: "segment",
        value,
    })
}

pub async fn sessions(pool: &PgPool) -> Result<Vec<SessionRow>, TablesError> {
    let mut rows = regular_sessions(pool).await?;
    rows.extend(special_sessions(pool).await?);
    Ok(rows)
}

async fn special_sessions(pool: &PgPool) -> Result<Vec<SessionRow>, TablesError> {
    let table = "special_sessions";
    let rows: Vec<SpecialColumns> = sqlx::query_as(
        "select id, exchange, segment, open, close, date from special_sessions order by id",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(id, exchange_name, segment_name, open, close, date)| {
            Ok(SessionRow {
                id,
                exchange: exchange(table, id, exchange_name)?,
                segment: segment(table, id, segment_name)?,
                open,
                close,
                expiring_index_close: None,
                effective_from: date,
                verified: false,
                on_date: Some(date),
            })
        })
        .collect()
}

async fn regular_sessions(pool: &PgPool) -> Result<Vec<SessionRow>, TablesError> {
    let rows: Vec<SessionColumns> = sqlx::query_as(
        "select id, exchange, segment, open, close, expiring_index_close, effective_from, \
         verified from market_sessions order by id",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(id, exchange_name, segment_name, open, close, expiring, from, verified)| {
                Ok(SessionRow {
                    id,
                    exchange: exchange("market_sessions", id, exchange_name)?,
                    segment: segment("market_sessions", id, segment_name)?,
                    open,
                    close,
                    expiring_index_close: expiring,
                    effective_from: from,
                    verified,
                    on_date: None,
                })
            },
        )
        .collect()
}

pub async fn holidays(pool: &PgPool) -> Result<Vec<HolidayRow>, TablesError> {
    let mut rows = days_of(pool, "exchange_holidays", DayKind::Holiday).await?;
    rows.extend(days_of(pool, "full_weekend_sessions", DayKind::FullSession).await?);
    Ok(rows)
}

async fn days_of(
    pool: &PgPool,
    table: &'static str,
    kind: DayKind,
) -> Result<Vec<HolidayRow>, TablesError> {
    let query = format!("select id, date, exchange from {table} order by date, id");
    let rows: Vec<(i64, Date, String)> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .fetch_all(pool)
        .await?;
    rows.into_iter()
        .map(|(id, date, exchange_name)| {
            Ok(HolidayRow {
                date,
                exchange: exchange(table, id, exchange_name)?,
                kind,
            })
        })
        .collect()
}

pub async fn risk_free_rates(pool: &PgPool) -> Result<Vec<RiskFreeRateRow>, TablesError> {
    let rows: Vec<(i64, Date, i64)> = sqlx::query_as(
        "select id, effective_from, rate_ppb from risk_free_rates order by effective_from, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, effective_from, rate_ppb)| RiskFreeRateRow {
            id,
            effective_from,
            rate_ppb,
        })
        .collect())
}

type PlanColumns = (
    i64,
    String,
    String,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Date,
    bool,
);

pub async fn plan_rows(pool: &PgPool, name: &str) -> Result<Vec<BrokeragePlanRow>, TablesError> {
    let rows: Vec<PlanColumns> = sqlx::query_as(
        "select id, name, instrument_kind, per_order_paise, pct_ppb, cap_paise, effective_from, \
         verified from brokerage_plans where name = $1 order by id",
    )
    .bind(name)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(id, name, kind, per_order_paise, pct_ppb, cap_paise, effective_from, verified)| {
                let table = "brokerage_plans";
                Ok(BrokeragePlanRow {
                    id,
                    name,
                    instrument_kind: named(
                        table,
                        id,
                        "instrument kind",
                        &kind,
                        InstrumentKind::from_name,
                    )?,
                    per_order_paise,
                    pct_ppb,
                    cap_paise,
                    effective_from,
                    verified,
                })
            },
        )
        .collect()
}

pub async fn brokerage_plan(
    pool: &PgPool,
    id: i64,
) -> Result<Option<(String, Vec<BrokeragePlanRow>)>, TablesError> {
    let name: Option<String> = sqlx::query_scalar("select name from brokerage_plans where id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some(name) = name else {
        return Ok(None);
    };
    let rows = plan_rows(pool, &name).await?;
    Ok(Some((name, rows)))
}

pub const GST_ON_BROKERAGE: &str = "brokerage";

fn named<T>(
    table: &'static str,
    id: i64,
    what: &'static str,
    value: &str,
    from_name: impl Fn(&str) -> Option<T>,
) -> Result<T, TablesError> {
    from_name(value).ok_or_else(|| TablesError::Unknown {
        table,
        id,
        what,
        value: value.to_string(),
    })
}

pub async fn lot_sizes<'e>(executor: impl PgExecutor<'e>) -> Result<Vec<LotSizeRow>, TablesError> {
    let rows: Vec<(i64, String, String, i32, Date, bool)> = sqlx::query_as(
        "select id, underlying, instrument_kind, lot_size, first_expiry, verified from lot_sizes \
         order by id",
    )
    .fetch_all(executor)
    .await?;
    rows.into_iter()
        .map(|(id, underlying, kind, lot_size, first_expiry, verified)| {
            Ok(LotSizeRow {
                id,
                underlying,
                instrument_kind: named(
                    "lot_sizes",
                    id,
                    "instrument kind",
                    &kind,
                    InstrumentKind::from_name,
                )?,
                lot_size,
                first_expiry,
                verified,
            })
        })
        .collect()
}

type ChargeColumns = (
    i64,
    String,
    String,
    String,
    String,
    String,
    i64,
    Option<Vec<String>>,
    Date,
    bool,
);

pub async fn charges(pool: &PgPool) -> Result<Vec<ChargeRow>, TablesError> {
    let rows: Vec<ChargeColumns> = sqlx::query_as(
        "select id, exchange, instrument_kind, component, side, basis, rate_ppb, applies_to, \
         effective_from, verified from charge_rates order by id",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(
                id,
                exchange_name,
                kind,
                component,
                side,
                basis,
                rate_ppb,
                applies_to,
                from,
                verified,
            )| {
                let table = "charge_rates";
                let applies_to = applies_to
                    .map(|names| {
                        names
                            .iter()
                            .filter(|name| name.as_str() != GST_ON_BROKERAGE)
                            .map(|name| {
                                named(table, id, "component", name, ChargeComponent::from_name)
                            })
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?;
                Ok(ChargeRow {
                    id,
                    exchange: exchange(table, id, exchange_name)?,
                    instrument_kind: named(
                        table,
                        id,
                        "instrument kind",
                        &kind,
                        InstrumentKind::from_name,
                    )?,
                    component: named(
                        table,
                        id,
                        "component",
                        &component,
                        ChargeComponent::from_name,
                    )?,
                    side: named(table, id, "side", &side, ChargeSide::from_name)?,
                    basis: named(table, id, "basis", &basis, ChargeBasis::from_name)?,
                    rate_ppb,
                    applies_to,
                    effective_from: from,
                    verified,
                })
            },
        )
        .collect()
}
