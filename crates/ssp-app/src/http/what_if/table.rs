use super::line::{MOVED, legs_of, to_paise};
use super::picture::{in_steps, to_millionths};
use super::{desk_of, not_started};
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::replays::{answered, refused, session_of};
use crate::replay::day::Watched;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::RealAsked;
use crate::replay::whatif::engine::rule_of;
use crate::replay::whatif::installed::Desk;
use crate::replay::whatif::shelf::Shown;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use ssp_core::whatif::at_the_market::Last;
use ssp_core::whatif::form::Way;
use ssp_core::whatif::grid::{self, Down, Goes, LATER, Row};
use ssp_core::whatif::here::Here;
use ssp_core::whatif::highest::{FIRST_QUARTER, Seen};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::level_marks::{self, JUDGED_AT, Says};
use ssp_core::whatif::peak::{Reached, Untold};
use ssp_core::whatif::price::Contract;
use ssp_core::whatif::spot::{Hours, MINUTE};
use ssp_core::whatif::steps::Steps;
use uuid::Uuid;

const PAISE: f64 = 100.0;
const STEPS: [i64; 3] = [5_000, 10_000, 20_000];
const USUAL_STEP: i64 = STEPS[1];
const EACH_SIDE: i64 = 4;
const WITHIN: [u64; 4] = [15, 30, 60, 120];
const VOLATILITY: std::ops::RangeInclusive<f64> = 0.01..=5.0;
const PRICE: std::ops::RangeInclusive<i64> = 5..=100_000_000;
const NOT_PRICED: &str = "the picture has no prices";
const ONE_OF_STEPS: &str = "5000, 10000 or 20000";
const A_LEVEL: &str = "a level in paise between half and twice that of the picture";
const A_PRICE: &str = "a price in paise, from 5 on";
const A_MINUTE: &str = "a whole minute of this day, before the option settles or the day closes";
const ONE_OF_SIDES: &str = "time or volatility";
const ONE_OF_LATER: &str = "0, 30, 60 or 120 minutes, for the side of volatility alone";
const A_VOLATILITY: &str =
    "a yearly volatility from 0.01 to 5 with within=15, 30, 60 or 120, for the side of time alone";

#[derive(Debug, Clone, Deserialize)]
pub struct TableAsked {
    pub contract: String,
    pub version: Option<u64>,
    pub step: Option<i64>,
    pub index: Option<i64>,
    pub price: Option<i64>,
    pub at: Option<u64>,
    pub wanted: Option<i64>,
    pub side: Option<String>,
    pub later: Option<u64>,
    pub volatility: Option<f64>,
    pub within: Option<u64>,
    pub live: Option<bool>,
}

struct Place {
    index: f64,
    second: u64,
    is_the_market_s: bool,
}

struct Table<'a> {
    shown: &'a Shown,
    desk: &'a Desk,
    legs: &'a [Contract],
    seen: Seen,
    last: Option<Last>,
    lots: &'a [LotSizeRow],
}

fn is_one_of<T: PartialEq>(asked: Option<T>, all: &[T]) -> bool {
    asked.is_none_or(|asked| all.contains(&asked))
}

impl TableAsked {
    fn down(&self) -> Result<Down, ApiError> {
        let goes = match (self.volatility, self.within) {
            (None, None) => None,
            (Some(yearly), Some(within)) => {
                let is_one = VOLATILITY.contains(&yearly) && WITHIN.contains(&within);
                let goes = is_one.then_some(Goes { yearly, within });
                Some(goes.ok_or_else(|| refused("volatility", A_VOLATILITY))?)
            }
            _ => return Err(refused("volatility", A_VOLATILITY)),
        };
        match self.side.as_deref() {
            None | Some("time") if self.later.is_some() => Err(refused("later", ONE_OF_LATER)),
            None | Some("time") => Ok(Down::Time { goes }),
            Some("volatility") if goes.is_some() => Err(refused("volatility", A_VOLATILITY)),
            Some("volatility") => {
                let later = self.later.unwrap_or(0);
                let is_one = LATER.contains(&later);
                let down = is_one.then_some(Down::Volatility { later });
                down.ok_or_else(|| refused("later", ONE_OF_LATER))
            }
            Some(_) => Err(refused("side", ONE_OF_SIDES)),
        }
    }

    fn checked(&self) -> Result<(), ApiError> {
        if !is_one_of(self.step, &STEPS) {
            return Err(refused("step", ONE_OF_STEPS));
        }
        for (name, price) in [("price", self.price), ("wanted", self.wanted)] {
            if price.is_some_and(|price| !PRICE.contains(&price)) {
                return Err(refused(name, A_PRICE));
            }
        }
        self.down().map(|_| ())
    }

    fn place(&self, here: &Here<'_>, hours: Hours) -> Result<Place, ApiError> {
        let (index, now) = (here.index(), here.second());
        let level = self.index.map(|paise| paise as f64 / PAISE);
        if level.is_some_and(|level| !(0.5 * index..=2.0 * index).contains(&level)) {
            return Err(refused("index", A_LEVEL));
        }
        let second = self.at.map_or(now, |at| at / MILLIS);
        let is_whole = self.at.is_none_or(|at| at.is_multiple_of(MINUTE * MILLIS));
        if !is_whole || second <= hours.open || second >= hours.close {
            return Err(refused("at", A_MINUTE));
        }
        let level = level.unwrap_or(index);
        Ok(Place {
            index: level,
            second,
            is_the_market_s: (level, second) == (index, now),
        })
    }
}

fn reached(found: Option<Reached>) -> Value {
    json!(found.map(|found| json!({"paise": found.paise, "ts": found.second * MILLIS})))
}

impl Table<'_> {
    fn known(&self) -> &Known {
        &self.shown.picture.known
    }

    fn stands<'h>(
        &self,
        here: &Here<'h>,
        (place, price): (&Place, Option<i64>),
    ) -> Result<Here<'h>, Untold> {
        let stands = here.standing_on((place.index, place.second), price.is_some())?;
        match price {
            Some(paise) => stands.costing(self.legs, paise as f64 / PAISE),
            None => Ok(stands),
        }
    }

    fn needs(&self, row: &Row, now: u64) -> Vec<Value> {
        let marks = &self.desk.installed.level_marks;
        let ahead = match row.is_settlement {
            true => JUDGED_AT[0],
            false => (row.second - now) / MINUTE,
        };
        let days_left = self.known().day().days_left;
        let asked = level_marks::Asked::of(self.legs);
        let each = Way::ALL.into_iter().zip(["below", "above"]).zip(row.needs);
        let each = each.filter_map(|((way, name), level)| {
            let says = asked.map_or(Says::NotJudged, |asked| {
                marks.says((asked, way), days_left, ahead)
            });
            let level = level?.map_err(Untold::name);
            let level = says.name().map_or(level, Err);
            Some(json!({
                "way": name,
                "paise": level.ok().map(to_paise),
                "missing": level.err(),
            }))
        });
        each.collect()
    }

    fn row(&self, row: &Row, (now, price): (u64, i64)) -> Value {
        let ahead = (row.second - now) / MINUTE;
        let cells = |of: &dyn Fn(&grid::Cell) -> i64| {
            let cells = row.cells.iter().map(|cell| cell.as_ref().ok().map(of));
            cells.collect::<Vec<Option<i64>>>()
        };
        let paise = |cell: &grid::Cell| in_steps(cell.worth);
        let (index, time) = (
            |cell: &grid::Cell| in_steps(cell.parts.index),
            |cell: &grid::Cell| in_steps(cell.parts.time),
        );
        let missing = row.cells.iter().map(|cell| cell.err().map(Untold::name));
        json!({
            "is_settlement": row.is_settlement,
            "ts": row.second * MILLIS,
            "minutes": (!row.is_settlement).then_some(ahead),
            "times": row.times,
            "iv": row.yearly.map(to_millionths),
            "paise": cells(&paise),
            "index_paise": cells(&index),
            "time_paise": cells(&time),
            "volatility_paise": cells(&|cell| paise(cell) - price - index(cell) - time(cell)),
            "missing": missing.collect::<Vec<Option<&str>>>(),
            "needs": self.needs(row, now),
        })
    }

    fn told(&self, asked: &TableAsked) -> Result<Value, ApiError> {
        let (known, installed) = (self.known(), &self.desk.installed);
        let rule = rule_of(installed, known);
        let rule = rule.map_err(|why| not_started(why.name(), NOT_PRICED))?;
        let here = Here::now(Steps {
            known,
            behind: &self.shown.setting.start.behind,
            dialled: &rule,
        });
        let market = here.at_the_market(self.legs, (self.seen.now, self.last));
        let here = &market.here;
        let place = asked.place(here, known.hours())?;
        let step = asked.step.unwrap_or(USUAL_STEP);
        let middle = (to_paise(place.index) as f64 / step as f64).round() as i64;
        let levels = (middle - EACH_SIDE..=middle + EACH_SIDE).map(|at| at * step);
        let levels: Vec<i64> = levels.collect();
        let stands = self.stands(here, (&place, asked.price));
        let worth = stands.as_ref().map_err(|why| *why);
        let worth = worth.and_then(|stands| stands.worth_now(self.legs));
        let (price, price_is) = match (asked.price, market.price) {
            (Some(price), _) => (Some(price), "typed"),
            (None, Some(traded)) if place.is_the_market_s => (Some(traded), "traded"),
            _ => (worth.ok().map(in_steps), "by_the_rule"),
        };
        let traded = market.traded.filter(|_| place.is_the_market_s);
        let half_past_nine = known.hours().open + FIRST_QUARTER;
        let seen = self
            .last
            .map_or(self.seen, |last| self.seen.and(last, half_past_nine));
        let (seen, higher_before) = (seen.highest, seen.higher_before);
        let wanted = asked.wanted.or(seen.map(|seen| seen.paise)).or(price);
        let grid_asked = |wanted: i64| -> Result<grid::Asked, ApiError> {
            Ok(grid::Asked {
                legs: self.legs.to_vec(),
                levels: levels.iter().map(|paise| *paise as f64 / PAISE).collect(),
                wanted: wanted as f64 / PAISE,
                down: asked.down()?,
            })
        };
        let grid_asked = wanted.map(grid_asked).transpose()?;
        let rows = stands.as_ref().map_err(|why| *why).and_then(|stands| {
            let asked = grid_asked.as_ref().ok_or(Untold::NoPrice)?;
            stands.grid(asked)
        });
        let yearly = stands.as_ref().ok().zip(self.legs.first());
        let yearly = yearly.and_then(|(stands, leg)| stands.yearly_now(leg.strike));
        let missing = rows.as_ref().err().map(|why| why.name());
        let rows = rows.ok().zip(price).map(|(rows, price)| {
            let rows = rows.iter();
            let rows = rows.map(|row| self.row(row, (place.second, price)));
            rows.collect::<Vec<Value>>()
        });
        let day = known.day();
        let index = installed.ground.index().name();
        let lot = lot_size_in_force(self.lots, index, InstrumentKind::IndexOption, day.expiry);
        Ok(json!({
            "version": self.shown.version,
            "minute_ts": known.second() * MILLIS,
            "contract": asked.contract,
            "strike_paise": self.legs.first().map(|leg| to_paise(leg.strike)),
            "days_left": day.days_left,
            "lot_units": lot.map(|lot| lot.lot_size),
            "now": {
                "ts": place.second * MILLIS,
                "index_paise": to_paise(place.index),
                "price_paise": price,
                "price_is": price_is,
                "last_trade_paise": traded,
                "iv": yearly.map(to_millionths),
            },
            "wanted_paise": wanted,
            "highest": reached(seen),
            "higher_before_half_past_nine": reached(higher_before),
            "levels_paise": levels,
            "nearest": EACH_SIDE,
            "rows": rows,
            "missing": missing,
        }))
    }
}

pub async fn table(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<TableAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    asked.checked()?;
    let shown = handle.shelf().shown().ok_or_else(ApiError::not_found)?;
    let moved = || ApiError::what_if_moved(MOVED);
    if asked
        .version
        .is_some_and(|version| version != shown.version)
    {
        return Err(moved());
    }
    let known = &shown.picture.known;
    let legs = legs_of(known, &asked.contract)?;
    let last = match (&handle.watched, asked.live) {
        (Watched::Index(underlying), Some(true)) => {
            let quotes = state.live.quotes(*underlying);
            quotes.and_then(|(_, quotes)| Last::of(&quotes, known, &legs))
        }
        _ => None,
    };
    let desk = desk_of(&state, &handle.watched).await?;
    let lots = tables::lot_sizes(state.pool()?).await;
    let lots = lots.map_err(ApiError::internal)?;
    let real = RealAsked {
        desk: desk.clone(),
        shown: shown.clone(),
        second: shown.picture.known.second(),
        legs: legs.clone(),
    };
    let real = handle.real(real).await.map_err(answered)?;
    let seen = real.ok_or_else(moved)?.seen;
    let read = tokio::task::spawn_blocking(move || {
        let table = Table {
            shown: &shown,
            desk: &desk,
            legs: &legs,
            seen,
            last,
            lots: &lots,
        };
        table.told(&asked)
    });
    read.await.map_err(ApiError::internal)?.map(Json)
}
