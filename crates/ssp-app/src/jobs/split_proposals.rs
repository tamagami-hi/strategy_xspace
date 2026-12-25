use crate::db::audit::{self, AuditEvent};
use crate::db::stock_splits::{self, NewSplit};
use crate::db::tables;
use crate::jobs::lot_rises::{LotRise, LotRises};
use serde_json::json;
use sqlx::{FromRow, PgPool};
use ssp_core::calendar::market::is_trading_day;
use ssp_core::exchange::Exchange;
use ssp_core::tables::HolidayRow;
use std::collections::BTreeMap;
use time::{Date, Duration, OffsetDateTime};

pub const SAME_ACTION_DAYS: i32 = 10;
const MOST_BONUS_SHARES: i32 = 5;
const LONGEST_BREAK_DAYS: i64 = 10;
const MOST_STOCKS_OUTSIDE_A_REVISION: usize = 3;

const CHANGED: &str = "with seen as (select day, underlying, expiry, lot_size, file_name, \
    lag(lot_size) over contract as was, lag(day) over contract as was_day from lot_days \
    where source = 'nse' and instrument_kind in ('stock_future', 'stock_option') \
    window contract as (partition by underlying, instrument_kind, expiry order by day)) \
    select underlying, day, max(was_day) as was_day, min(file_name) as file_name, \
    min(lot_size / gcd(lot_size, was)) as new_shares, min(was / gcd(lot_size, was)) as old_shares, \
    min(expiry) as expiry, (array_agg(lot_size order by expiry))[1] as lot, \
    (array_agg(was order by expiry))[1] as was, bool_and(lot_size > was) as is_rise, \
    bool_and(lot_size <> was) and count(distinct (lot_size / gcd(lot_size, was), \
    was / gcd(lot_size, was))) = 1 as is_one_ratio from seen where was is not null \
    group by underlying, day having bool_or(lot_size <> was) order by day, underlying";

#[derive(Debug, Clone, FromRow)]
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
    is_rise: bool,
    is_one_ratio: bool,
}

pub fn is_given_by_a_split(new_shares: i32, old_shares: i32) -> bool {
    let given = new_shares - old_shares;
    let is_bonus = old_shares <= MOST_BONUS_SHARES && given <= MOST_BONUS_SHARES;
    given > 0 && (old_shares == 1 || is_bonus)
}

pub fn next_session(holidays: &[HolidayRow], day: Date) -> Option<Date> {
    (1..=LONGEST_BREAK_DAYS)
        .filter_map(|ahead| day.checked_add(Duration::days(ahead)))
        .find(|date| is_trading_day(holidays, Exchange::Nse, *date))
}

impl Changed {
    fn is_split_or_bonus(&self) -> bool {
        self.is_one_ratio && is_given_by_a_split(self.new_shares, self.old_shares)
    }

    fn note(&self, earliest: Option<Date>) -> String {
        let gap = earliest.map_or_else(String::new, |earliest| {
            format!(
                " No file between {} and {} was read, so the first day can be as early as {earliest}.",
                self.was_day, self.day
            )
        });
        format!(
            "NSE raised the lot of every living contract: the one expiring on {} from {} (file of \
             {}) to {} (file of {}).{gap} A revision of the lot can look the same, and no price \
             step was checked; in its files of September to December 2026 each such rise was a \
             split or a bonus.",
            self.expiry, self.was, self.was_day, self.lot, self.day
        )
    }
}

fn unexplained_rises(changed: &[Changed]) -> Vec<LotRise> {
    let mut stocks = BTreeMap::<Date, usize>::new();
    for change in changed {
        *stocks.entry(change.day).or_default() += 1;
    }
    changed
        .iter()
        .filter(|change| change.is_rise && !change.is_split_or_bonus())
        .filter(|change| stocks[&change.day] <= MOST_STOCKS_OUTSIDE_A_REVISION)
        .map(|change| LotRise {
            symbol: change.underlying.clone(),
            day: change.day,
            was: change.was,
            lot: change.lot,
        })
        .collect()
}

pub async fn propose(
    pool: &PgPool,
    rises: &LotRises,
    now: OffsetDateTime,
) -> anyhow::Result<usize> {
    let holidays = tables::holidays(pool).await?;
    let changed: Vec<Changed> = sqlx::query_as(CHANGED).fetch_all(pool).await?;
    rises.keep(unexplained_rises(&changed));
    let mut proposed = 0;
    for change in changed {
        if !change.is_split_or_bonus() {
            continue;
        }
        let Some(first_day) = next_session(&holidays, change.day) else {
            tracing::warn!("no session of NSE follows {} within days", change.day);
            continue;
        };
        let unread = next_session(&holidays, change.was_day).filter(|day| *day < change.day);
        let earliest = unread.and_then(|day| next_session(&holidays, day));
        proposed += usize::from(enter(pool, &change, (first_day, earliest), now).await?);
    }
    Ok(proposed)
}

async fn enter(
    pool: &PgPool,
    change: &Changed,
    (first_day, earliest): (Date, Option<Date>),
    now: OffsetDateTime,
) -> anyhow::Result<bool> {
    let mut transaction = pool.begin().await?;
    let known: bool = sqlx::query_scalar(
        "select exists (select 1 from stock_splits where symbol = $1 \
         and (abs(first_day - $2) <= $3 or lots_day = $4))",
    )
    .bind(&change.underlying)
    .bind(first_day)
    .bind(SAME_ACTION_DAYS)
    .bind(change.day)
    .fetch_one(&mut *transaction)
    .await?;
    if known {
        return Ok(false);
    }
    let (source, note) = (
        format!("nse {} {}", change.file_name, change.day),
        change.note(earliest),
    );
    let split = NewSplit {
        symbol: &change.underlying,
        first_day,
        new_shares: change.new_shares,
        old_shares: change.old_shares,
        kind: None,
        event: None,
        source: &source,
        note: &note,
    };
    let id = stock_splits::insert(&mut transaction, &split, (None, Some(change.day)), now).await?;
    let detail = json!({
        "symbol": split.symbol, "first_day": first_day.to_string(),
        "new_shares": split.new_shares, "old_shares": split.old_shares,
        "source": source, "note": note,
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
