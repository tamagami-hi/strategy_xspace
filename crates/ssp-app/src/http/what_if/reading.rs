use super::NOT_BUILT_YET;
use super::line::{PlaceAsked, Read, drawn, to_paise};
use super::picture::{in_steps, to_millionths};
use super::time_alone::time_alone;
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::replay::whatif::engine::rule_of;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use ssp_core::whatif::moves::{Cell, INDEX_PERCENT, VOLATILITY_TIMES, on_a_line as moved_on};
use ssp_core::whatif::picture::LINES;
use ssp_core::whatif::price::Contract;
use ssp_core::whatif::priced::priced_in;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::steps::Steps;
use ssp_core::whatif::stood::Stood;
use ssp_core::whatif::why::{Parts, on_a_line};
use uuid::Uuid;

const PERCENT: f64 = 100.0;
const HALTED: &str = "halted";
const SETTLING: &str = "part_of_the_settlement_is_known";
const NOT_PASSED: &str = "prices_not_passed";

#[derive(Debug, Deserialize)]
pub struct ReadingAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
    pub contract: String,
}

struct Named {
    contract: String,
    legs: Vec<Contract>,
    lots: Vec<LotSizeRow>,
}

fn why(read: &Read<'_>, legs: &[Contract]) -> Result<Value, &'static str> {
    let path = read.path();
    let parts = on_a_line(&read.pricer, legs, (path, read.minute));
    let last = parts.last().copied().flatten().ok_or(HALTED)?;
    let from = read.shown_price(legs, (path, 0)).ok_or(HALTED)?;
    let each = |of: fn(&Parts) -> Option<i64>| {
        let told = parts.iter().map(|parts| parts.as_ref().and_then(of));
        told.collect::<Vec<Option<i64>>>()
    };
    Ok(json!({
        "from_paise": from,
        "by_the_minute": {
            "index_paise": each(|parts| Some(parts.index)),
            "time_paise": each(|parts| Some(parts.time)),
            "volatility_paise": each(|parts| parts.volatility),
            "smile_paise": each(|parts| parts.smile),
            "futures_gap_paise": each(|parts| Some(parts.futures_gap)),
        },
        "to_paise": last.changed.map(|changed| from + changed),
        "index_paise": last.index,
        "index_beyond_delta_paise": last.index_beyond_delta,
        "time_paise": last.time,
        "volatility_paise": last.volatility,
        "smile_paise": last.smile,
        "futures_gap_paise": last.futures_gap,
        "left_over_paise": last.left_over,
    }))
}

struct Greeks {
    spot: f64,
    price: Option<i64>,
    yearly: Option<f64>,
    delta: Option<f64>,
    gamma: Option<f64>,
    theta: Option<f64>,
    vega: Option<f64>,
    up: Option<f64>,
    down: Option<f64>,
}

fn over<T>(legs: &[T], of: impl Fn(&T) -> Option<f64>) -> Option<f64> {
    legs.iter().map(of).sum()
}

impl Greeks {
    fn now(read: &Read<'_>, steps: &Steps<'_>, legs: &[Contract]) -> Self {
        let formula = |of: &Contract| steps.by_the_formula(*of);
        let step = strike_step(read);
        let moved = |sign: f64| over(legs, |leg| steps.moved(*leg, sign * step?).held);
        let in_an_hour = read.known.second() + 60 * MINUTE;
        Self {
            spot: read.known.moment().index,
            price: read.shown_price(legs, (read.path(), 0)),
            yearly: legs.first().and_then(formula).map(|(yearly, _)| yearly),
            delta: over(legs, |leg| Some(formula(leg)?.1.delta)),
            gamma: over(legs, |leg| Some(formula(leg)?.1.gamma)),
            theta: over(legs, |leg| steps.takes(*leg, in_an_hour)).map(|taken| -taken),
            vega: over(legs, |leg| steps.by_a_point(*leg)),
            up: moved(1.0),
            down: moved(-1.0),
        }
    }

    fn on_a_line(read: &Read<'_>, legs: &[Contract], line: usize) -> Option<Self> {
        let at = (read.picture.lines[line], read.minute);
        let stood = legs
            .iter()
            .map(|leg| Stood::on_a_line(&read.pricer, *leg, at));
        let stood = stood.collect::<Option<Vec<Stood>>>()?;
        let step = strike_step(read);
        let moved = |sign: f64| over(&stood, |leg| leg.moved(sign * step?));
        Some(Self {
            spot: stood.first()?.spot,
            price: read.shown_price(legs, at),
            yearly: stood.first().map(|stood| stood.yearly),
            delta: over(&stood, |leg| Some(leg.greeks()?.delta)),
            gamma: over(&stood, |leg| Some(leg.greeks()?.gamma)),
            theta: None,
            vega: over(&stood, Stood::by_a_point),
            up: moved(1.0),
            down: moved(-1.0),
        })
    }

    fn told(&self, without_theta: Option<&'static str>) -> Value {
        let mut missing = Map::from_iter([("with_the_smile".to_string(), json!(NOT_PASSED))]);
        if let Some(reason) = without_theta.filter(|_| self.theta.is_none()) {
            missing.insert("theta_next_hour".to_string(), json!(reason));
        }
        json!({
            "spot_paise": in_steps(self.spot),
            "price_paise": self.price,
            "iv": self.yearly.map(to_millionths),
            "delta": self.delta.map(to_millionths),
            "gamma": self.gamma.map(to_millionths),
            "theta_next_hour_paise": self.theta.map(in_steps),
            "vega_a_point_paise": self.vega.map(in_steps),
            "one_strike_up_paise": self.up.map(in_steps),
            "one_strike_down_paise": self.down.map(in_steps),
            "one_strike_up_with_the_smile_paise": null,
            "one_strike_down_with_the_smile_paise": null,
            "missing": missing,
        })
    }
}

fn strike_step(read: &Read<'_>) -> Option<f64> {
    let strikes = read.known.prices().strikes.windows(2);
    let steps = strikes.map(|pair| pair[1] - pair[0]);
    steps.min_by(f64::total_cmp)
}

fn greeks(read: &Read<'_>, steps: &Steps<'_>, legs: &[Contract]) -> Value {
    let mut missing = Map::from_iter([
        ("lines.real".to_string(), json!(NOT_BUILT_YET)),
        (
            "lines.added".to_string(),
            super::added_line(&read.shown.setting),
        ),
    ]);
    let mut lines = Map::from_iter(["added", "real"].map(|name| (name.to_string(), Value::Null)));
    for (line, name) in LINES.iter().enumerate() {
        let told = Greeks::on_a_line(read, legs, line);
        if told.is_none() {
            missing.insert(format!("lines.{name}"), json!(HALTED));
        }
        let told = told.map(|greeks| greeks.told(Some(NOT_BUILT_YET)));
        lines.insert(name.to_string(), json!(told));
    }
    json!({
        "picture": Greeks::now(read, steps, legs).told(Some(SETTLING)),
        "lines": lines,
        "missing": missing,
    })
}

fn smile(read: &Read<'_>, steps: &Steps<'_>) -> Value {
    let calls = read.known.prices().strikes.iter().map(|strike| Contract {
        side: Side::Call,
        strike: *strike,
    });
    let calls: Vec<Contract> = calls
        .filter(|call| !read.pricer.is_beyond(call.strike))
        .collect();
    let point = |strike: f64, yearly: Option<f64>| json!({"strike_paise": to_paise(strike), "iv": yearly.map(to_millionths)});
    let start = calls.iter().map(|call| {
        let yearly = steps.by_the_formula(*call).map(|(yearly, _)| yearly);
        point(call.strike, yearly)
    });
    let there = calls.iter().map(|call| {
        let stood = Stood::on_a_line(&read.pricer, *call, (read.path(), read.minute));
        point(call.strike, stood.map(|stood| stood.yearly))
    });
    json!({"start": start.collect::<Vec<Value>>(), "there": there.collect::<Vec<Value>>()})
}

fn table(read: &Read<'_>, legs: &[Contract]) -> Result<Value, &'static str> {
    let at = (read.path(), read.minute);
    let tables = legs.iter().map(|leg| moved_on(&read.pricer, *leg, at));
    let tables = tables.collect::<Result<Vec<_>, _>>();
    let tables = tables.map_err(|why| why.name())?;
    let cells = |row: usize, column: usize| tables.iter().map(move |table| table[row][column]);
    let shown = |row, column| {
        let prices = cells(row, column).map(|cell: Cell| cell.price);
        prices.sum::<Option<f64>>().map(in_steps)
    };
    let beyond = |row, column| cells(row, column).any(|cell| cell.beyond);
    let (rows, columns) = (0..VOLATILITY_TIMES.len(), 0..INDEX_PERCENT.len());
    let paise = rows.clone().map(|row| {
        let row = columns.clone().map(|column| shown(row, column));
        row.collect::<Vec<Option<i64>>>()
    });
    let beyond = rows.map(|row| {
        let row = columns.clone().map(|column| beyond(row, column));
        row.collect::<Vec<bool>>()
    });
    Ok(json!({
        "index_percent": INDEX_PERCENT,
        "volatility_times": VOLATILITY_TIMES,
        "paise": paise.collect::<Vec<_>>(),
        "beyond_traded_strikes": beyond.collect::<Vec<_>>(),
    }))
}

fn moved_against_priced(read: &Read<'_>) -> Result<Value, &'static str> {
    let levels = read.picture.paths.spots().path(read.path());
    let behind = &read.shown.setting.start.behind;
    let found = priced_in(read.known, behind, &levels[..=read.minute]);
    let found = found.map_err(|why| why.name())?;
    let hundredths = |value: f64| (value * PERCENT).round() / PERCENT;
    Ok(json!({
        "priced_percent": hundredths(found.priced * PERCENT),
        "moved_percent": hundredths(found.moved * PERCENT),
        "times": hundredths(found.times()),
    }))
}

fn answer(read: &Read<'_>, named: &Named) -> Result<Value, ApiError> {
    let rule =
        rule_of(read.installed, read.known).map_err(|why| ApiError::conflict(why.to_string()))?;
    let steps = Steps {
        known: read.known,
        behind: &read.shown.setting.start.behind,
        dialled: &rule,
    };
    let legs = named.legs.as_slice();
    let day = read.known.day();
    let index = read.installed.ground.index().name();
    let lot = lot_size_in_force(&named.lots, index, InstrumentKind::IndexOption, day.expiry);
    let mut missing = Map::from_iter([
        ("peak".to_string(), json!(NOT_BUILT_YET)),
        ("range".to_string(), json!(NOT_BUILT_YET)),
    ]);
    let mut told = |name: &str, found: Result<Value, &'static str>| {
        found.unwrap_or_else(|reason| {
            missing.insert(name.to_string(), json!(reason));
            Value::Null
        })
    };
    let is_settling = read.pricer.moment(read.path(), read.minute);
    let is_settling = is_settling.is_some_and(|there| there.settling.share() < 1.0);
    let smile = match is_settling {
        true => Err(SETTLING),
        false => Ok(smile(read, &steps)),
    };
    let (why, smile) = (told("why", why(read, legs)), told("smile", smile));
    let priced = told("priced_in", moved_against_priced(read));
    let table = told("table", table(read, legs));
    Ok(json!({
        "version": read.shown.version,
        "line": LINES[read.line],
        "ts": read.ts(),
        "contract": named.contract,
        "lot_units": lot.map(|lot| lot.lot_size),
        "why": why,
        "time": time_alone(read, &steps, legs),
        "greeks": greeks(read, &steps, legs),
        "peak": null,
        "smile": smile,
        "priced_in": priced,
        "table": table,
        "range": null,
        "missing": missing,
    }))
}

pub async fn reading(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<ReadingAsked>,
) -> Result<Json<Value>, ApiError> {
    let place = PlaceAsked {
        line: asked.line,
        ts: asked.ts,
        version: asked.version,
    };
    let drawn = drawn(&state, &signed, (id, &place)).await?;
    let lots = tables::lot_sizes(state.pool()?).await;
    let lots = lots.map_err(ApiError::internal)?;
    let contract = asked.contract;
    let answered = drawn.read(move |read| {
        let legs = read.legs(&contract)?;
        answer(
            read,
            &Named {
                contract,
                legs,
                lots,
            },
        )
    });
    answered.await.map(Json)
}
