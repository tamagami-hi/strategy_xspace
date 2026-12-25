use crate::admin::charges_look::days_to_look;
use crate::admin::lot_rises::open_rises;
use crate::db::stock_splits::{self, EnteredSplit};
use crate::db::{admin_rows, cost_rows};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::jobs::lot_rises::LotRise;
use serde::Serialize;
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::exchange::Exchange;
use ssp_core::results::settings::iso_date;
use std::collections::BTreeMap;
use time::{Date, Month};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitSeen {
    pub id: i64,
    pub symbol: String,
    #[serde(with = "iso_date")]
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: Option<String>,
    pub event: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HolidaysHeld {
    pub exchange: &'static str,
    pub held: i64,
    pub year_before: i64,
}

impl HolidaysHeld {
    fn is_short(&self) -> bool {
        self.held == 0 || self.held * 3 < self.year_before * 2
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToDo {
    SplitToConfirm {
        split: SplitSeen,
    },
    LotRises {
        #[serde(with = "iso_date")]
        day: Date,
        symbols: Vec<String>,
    },
    HolidaysMissing {
        year: i32,
        exchanges: Vec<HolidaysHeld>,
    },
    RateChangeUndated {
        rate_ppb: i64,
        #[serde(with = "iso_date")]
        last_week_before: Date,
        #[serde(with = "iso_date")]
        first_week_at_rate: Date,
    },
    ChargesToCheck {
        #[serde(with = "iso_date")]
        from: Date,
        #[serde(with = "iso_date")]
        to: Date,
        exchanges: Vec<String>,
    },
}

fn splits_to_confirm(entered: &[EnteredSplit]) -> impl Iterator<Item = ToDo> {
    let waiting = entered
        .iter()
        .filter(|split| !split.is_confirmed && !split.is_removed);
    waiting.map(|split| ToDo::SplitToConfirm {
        split: SplitSeen {
            id: split.id,
            symbol: split.symbol.clone(),
            first_day: split.first_day,
            new_shares: split.new_shares,
            old_shares: split.old_shares,
            kind: split.kind.clone(),
            event: split.event.clone(),
        },
    })
}

fn rises_by_day(rises: Vec<LotRise>) -> impl Iterator<Item = ToDo> {
    let mut days = BTreeMap::<Date, Vec<String>>::new();
    for rise in rises {
        days.entry(rise.day).or_default().push(rise.symbol);
    }
    days.into_iter()
        .map(|(day, symbols)| ToDo::LotRises { day, symbols })
}

fn years_wanted(today: Date) -> impl Iterator<Item = i32> {
    let next = (today.month() == Month::December).then_some(today.year() + 1);
    std::iter::once(today.year()).chain(next)
}

async fn holidays_to_enter(pool: &PgPool, today: Date) -> sqlx::Result<Vec<ToDo>> {
    let counts = admin_rows::holiday_counts(pool, today.year() - 1).await?;
    let count = |year: i32, exchange: &str| {
        let mut own = counts.iter();
        own.find(|(held, name, _)| *held == year && name == exchange)
            .map_or(0, |(_, _, count)| *count)
    };
    let short = |year: i32| {
        let every = Exchange::ALL.map(Exchange::name).into_iter();
        let held = every.map(|exchange| HolidaysHeld {
            exchange,
            held: count(year, exchange),
            year_before: count(year - 1, exchange),
        });
        held.filter(HolidaysHeld::is_short).collect::<Vec<_>>()
    };
    Ok(years_wanted(today)
        .map(|year| (year, short(year)))
        .filter(|(_, exchanges)| !exchanges.is_empty())
        .map(|(year, exchanges)| ToDo::HolidaysMissing { year, exchanges })
        .collect())
}

async fn rate_changes_to_enter(state: &AppState, pool: &PgPool) -> Result<Vec<ToDo>, ApiError> {
    let changes = state.undated_rates.open(pool).await?;
    let undated = changes.iter().map(|change| ToDo::RateChangeUndated {
        rate_ppb: change.rate_ppb,
        last_week_before: change.last_week_before,
        first_week_at_rate: change.first_week_at_rate,
    });
    Ok(undated.collect())
}

async fn charges_to_check(pool: &PgPool, today: Date) -> sqlx::Result<Option<ToDo>> {
    let Some((from, to)) = days_to_look(today) else {
        return Ok(None);
    };
    let exchanges = cost_rows::exchanges_to_look_at(pool, (from, to)).await?;
    let is_due = !exchanges.is_empty();
    Ok(is_due.then_some(ToDo::ChargesToCheck {
        from,
        to,
        exchanges,
    }))
}

pub async fn to_do(state: &AppState) -> Result<Vec<ToDo>, ApiError> {
    let pool = state.pool()?;
    let today = state.clock.now().to_offset(IST).date();
    let entered = stock_splits::entered(pool).await?;
    let rises = open_rises(state, &entered).await?.unwrap_or_default();
    let splits = splits_to_confirm(&entered);
    let mut found: Vec<ToDo> = splits.chain(rises_by_day(rises)).collect();
    found.extend(holidays_to_enter(pool, today).await?);
    found.extend(rate_changes_to_enter(state, pool).await?);
    found.extend(charges_to_check(pool, today).await?);
    Ok(found)
}
