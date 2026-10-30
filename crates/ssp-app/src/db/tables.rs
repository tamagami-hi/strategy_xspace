use sqlx::PgPool;
use ssp_core::exchange::Exchange;
use ssp_core::tables::{HolidayRow, Segment, SessionRow};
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

pub async fn sessions(pool: &PgPool) -> Result<Vec<SessionRow>, TablesError> {
    let rows: Vec<SessionColumns> = sqlx::query_as(
        "select id, exchange, segment, open, close, expiring_index_close, effective_from, \
         verified from market_sessions order by id",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(id, exchange_name, segment, open, close, expiring, from, verified)| {
                Ok(SessionRow {
                    id,
                    exchange: exchange("market_sessions", id, exchange_name)?,
                    segment: Segment::from_name(&segment).ok_or(TablesError::Unknown {
                        table: "market_sessions",
                        id,
                        what: "segment",
                        value: segment.clone(),
                    })?,
                    open,
                    close,
                    expiring_index_close: expiring,
                    effective_from: from,
                    verified,
                })
            },
        )
        .collect()
}

pub async fn holidays(pool: &PgPool) -> Result<Vec<HolidayRow>, TablesError> {
    let rows: Vec<(i64, Date, String)> =
        sqlx::query_as("select id, date, exchange from exchange_holidays order by date, id")
            .fetch_all(pool)
            .await?;
    rows.into_iter()
        .map(|(id, date, exchange_name)| {
            Ok(HolidayRow {
                date,
                exchange: exchange("exchange_holidays", id, exchange_name)?,
            })
        })
        .collect()
}
