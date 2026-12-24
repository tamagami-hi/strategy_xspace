use crate::db::audit::{self, AuditEvent};
use crate::db::stock_splits::{self, NewSplit};
use crate::db::tables;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use ssp_core::calendar::market::is_trading_day;
use ssp_core::exchange::Exchange;
use ssp_core::splits::SplitKind;
use ssp_core::tables::HolidayRow;
use time::{Date, Duration, OffsetDateTime};

const SAME_ACTION_DAYS: i32 = 10;
const MOST_BONUS_SHARES: i32 = 5;
const LONGEST_BREAK_DAYS: i64 = 10;

const CHANGED: &str = "with seen as (select day, underlying, expiry, lot_size, file_name, \
    lag(lot_size) over contract as was, lag(day) over contract as was_day from lot_days \
    where source = 'nse' and instrument_kind in ('stock_future', 'stock_option') \
    window contract as (partition by underlying, instrument_kind, expiry order by day)) \
    select underlying, day, max(was_day) as was_day, min(file_name) as file_name, \
    min(lot_size / gcd(lot_size, was)) as new_shares, min(was / gcd(lot_size, was)) as old_shares, \
    min(expiry) as expiry, (array_agg(lot_size order by expiry))[1] as lot, \
    (array_agg(was order by expiry))[1] as was from seen where was is not null \
    group by underlying, day having bool_and(lot_size <> was) and count(distinct \
    (lot_size / gcd(lot_size, was), was / gcd(lot_size, was))) = 1 order by day, underlying";

#[derive(Debug, FromRow)]
struct Changed {
    underlying: String,
    day: Date,
    was_day: Date,
    file_name: String,
    new_shares: i32,
    old_shares: i32,
    expiry: Date,
    lot: i32,
    was: i32,
}

pub fn is_given_by_a_split(new_shares: i32, old_shares: i32) -> bool {
    let whole = old_shares == 1 || new_shares == 1;
    let bonus = new_shares - old_shares;
    whole || (old_shares <= MOST_BONUS_SHARES && (1..=MOST_BONUS_SHARES).contains(&bonus))
}

fn kind_of(new_shares: i32, old_shares: i32) -> SplitKind {
    match old_shares == 1 || new_shares == 1 {
        true => SplitKind::Split,
        false => SplitKind::Bonus,
    }
}

pub fn next_session(holidays: &[HolidayRow], day: Date) -> Option<Date> {
    (1..=LONGEST_BREAK_DAYS)
        .filter_map(|ahead| day.checked_add(Duration::days(ahead)))
        .find(|date| is_trading_day(holidays, Exchange::Nse, *date))
}

impl Changed {
    fn note(&self) -> String {
        format!(
            "NSE's lot of every living contract changed: the one expiring on {} from {} (file of \
             {}) to {} (file of {}). No price step was checked, and the lots cannot tell a split \
             from a bonus or a lot revision.",
            self.expiry, self.was, self.was_day, self.lot, self.day
        )
    }
}

pub async fn propose(pool: &PgPool, now: OffsetDateTime) -> anyhow::Result<usize> {
    let holidays = tables::holidays(pool).await?;
    let changed: Vec<Changed> = sqlx::query_as(CHANGED).fetch_all(pool).await?;
    let mut proposed = 0;
    for change in changed {
        if !is_given_by_a_split(change.new_shares, change.old_shares) {
            continue;
        }
        let Some(first_day) = next_session(&holidays, change.day) else {
            tracing::warn!("no session of NSE follows {} within days", change.day);
            continue;
        };
        proposed += usize::from(enter(pool, &change, first_day, now).await?);
    }
    Ok(proposed)
}

async fn enter(
    pool: &PgPool,
    change: &Changed,
    first_day: Date,
    now: OffsetDateTime,
) -> anyhow::Result<bool> {
    let mut transaction = pool.begin().await?;
    let known: bool = sqlx::query_scalar(
        "select exists (select 1 from stock_splits where symbol = $1 \
         and abs(first_day - $2) <= $3)",
    )
    .bind(&change.underlying)
    .bind(first_day)
    .bind(SAME_ACTION_DAYS)
    .fetch_one(&mut *transaction)
    .await?;
    if known {
        return Ok(false);
    }
    let (source, note) = (
        format!("nse {} {}", change.file_name, change.day),
        change.note(),
    );
    let split = NewSplit {
        symbol: &change.underlying,
        first_day,
        new_shares: change.new_shares,
        old_shares: change.old_shares,
        kind: kind_of(change.new_shares, change.old_shares),
        source: &source,
        note: &note,
    };
    let id = stock_splits::insert(&mut transaction, &split, None, now).await?;
    let detail = json!({
        "symbol": split.symbol, "first_day": first_day.to_string(),
        "new_shares": split.new_shares, "old_shares": split.old_shares,
        "kind": split.kind.name(), "source": source, "note": note,
    });
    let event = AuditEvent {
        actor_id: None,
        actor_username: None,
        action: "stock_split_proposed",
        target_kind: Some("stock_split"),
        target_id: Some(id.to_string()),
        access_email: None,
        address: None,
        detail: Some(detail),
    };
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok(true)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/split_proposals.rs"]
mod tests;
