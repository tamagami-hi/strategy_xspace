use crate::admin::rate_import::{open_changes, planned};
use crate::db::stock_splits::{self, EnteredSplit};
use crate::db::{admin_rows, cost_rows};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::jobs::lot_rises::LotRise;
use crate::jobs::split_proposals::SAME_ACTION_DAYS;
use serde::Serialize;
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::exchange::Exchange;
use ssp_core::rates::files::Change;
use ssp_core::results::settings::iso_date;
use time::{Date, Month};

const CHARGES_CHANGE_FROM: [Month; 2] = [Month::April, Month::October];
const DAYS_TO_LOOK: i64 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitSeen {
    pub symbol: String,
    #[serde(with = "iso_date")]
    pub first_day: Date,
    pub new_shares: i32,
    pub old_shares: i32,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToDo {
    SplitToConfirm {
        split: SplitSeen,
    },
    LotRise {
        symbol: String,
        #[serde(with = "iso_date")]
        day: Date,
        was: i32,
        lot: i32,
    },
    HolidaysMissing {
        year: i32,
        exchanges: Vec<&'static str>,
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
    },
}

fn splits_to_confirm(entered: &[EnteredSplit]) -> impl Iterator<Item = ToDo> {
    let waiting = entered.iter().filter(|split| split.is_waiting);
    waiting.map(|split| ToDo::SplitToConfirm {
        split: SplitSeen {
            symbol: split.symbol.clone(),
            first_day: split.first_day,
            new_shares: split.new_shares,
            old_shares: split.old_shares,
            kind: split.kind.clone(),
        },
    })
}

fn answers(split: &EnteredSplit, rise: &LotRise) -> bool {
    let apart = (split.first_day - rise.day).whole_days().abs();
    split.symbol == rise.symbol
        && (apart <= i64::from(SAME_ACTION_DAYS) || split.lots_day == Some(rise.day))
}

fn rises_to_explain(rises: Vec<LotRise>, entered: &[EnteredSplit]) -> impl Iterator<Item = ToDo> {
    let open = |rise: &LotRise| !entered.iter().any(|split| answers(split, rise));
    rises.into_iter().filter(open).map(|rise| ToDo::LotRise {
        symbol: rise.symbol,
        day: rise.day,
        was: rise.was,
        lot: rise.lot,
    })
}

fn years_wanted(today: Date) -> impl Iterator<Item = i32> {
    let next = (today.month() == Month::December).then_some(today.year() + 1);
    std::iter::once(today.year()).chain(next)
}

async fn holidays_to_enter(pool: &PgPool, today: Date) -> sqlx::Result<Vec<ToDo>> {
    let held = admin_rows::holiday_years(pool, today.year()).await?;
    let missing = |year: i32| {
        let is_missing = |exchange: &Exchange| {
            !held
                .iter()
                .any(|(held, name)| *held == year && name == exchange.name())
        };
        let names = Exchange::ALL.into_iter().filter(is_missing);
        names.map(Exchange::name).collect::<Vec<_>>()
    };
    Ok(years_wanted(today)
        .map(|year| (year, missing(year)))
        .filter(|(_, exchanges)| !exchanges.is_empty())
        .map(|(year, exchanges)| ToDo::HolidaysMissing { year, exchanges })
        .collect())
}

async fn rate_changes_to_enter(pool: &PgPool) -> Vec<ToDo> {
    let undated = |change: &Change| ToDo::RateChangeUndated {
        rate_ppb: change.rate_ppb,
        last_week_before: change.last_week_before,
        first_week_at_rate: change.first_week_at_rate,
    };
    match planned(pool).await {
        Ok(plan) => plan.iter().flat_map(open_changes).map(undated).collect(),
        Err(error) => {
            tracing::warn!("RBI's undated changes are not told: {}", error.message);
            Vec::new()
        }
    }
}

fn charges_change_from(today: Date) -> Option<Date> {
    CHARGES_CHANGE_FROM
        .into_iter()
        .filter_map(|month| Date::from_calendar_date(today.year(), month, 1).ok())
        .find(|from| (0..DAYS_TO_LOOK).contains(&(today - *from).whole_days()))
}

async fn charges_to_check(pool: &PgPool, today: Date) -> sqlx::Result<Option<ToDo>> {
    let Some(from) = charges_change_from(today) else {
        return Ok(None);
    };
    let is_entered = cost_rows::has_charge_from(pool, from).await?;
    Ok((!is_entered).then_some(ToDo::ChargesToCheck { from }))
}

pub async fn to_do(state: &AppState) -> Result<Vec<ToDo>, ApiError> {
    let pool = state.pool()?;
    let today = state.clock.now().to_offset(IST).date();
    let entered = stock_splits::every(pool).await?;
    let rises = rises_to_explain(state.lot_rises.read(), &entered);
    let mut found: Vec<ToDo> = splits_to_confirm(&entered).chain(rises).collect();
    found.extend(holidays_to_enter(pool, today).await?);
    found.extend(rate_changes_to_enter(pool).await);
    found.extend(charges_to_check(pool, today).await?);
    Ok(found)
}
