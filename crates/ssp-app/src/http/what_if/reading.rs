use super::added_line;
use super::line::{Line, On, PlaceAsked, REAL, Read, drawn, legs_of, to_paise, traded};
use super::picture::{ADDED, in_steps, to_millionths};
use super::time_alone::{an_hour_of_trading_after, time_alone};
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use ssp_core::whatif::ends::{Ends, NoEnds};
use ssp_core::whatif::known::Known;
use ssp_core::whatif::moves::{Cell, INDEX_PERCENT, VOLATILITY_TIMES, on_a_line, on_the_day};
use ssp_core::whatif::peak_answer::Sides;
use ssp_core::whatif::price::{Contract, shown_paise};
use ssp_core::whatif::priced::priced_in;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::stood::Stood;
use ssp_core::whatif::why::Parts;
use uuid::Uuid;

const PERCENT: f64 = 100.0;
const HALTED: &str = "halted";
const SETTLING: &str = "part_of_the_settlement_is_known";
const PAST_THE_EXPIRY: &str = "past_the_expiry";
const IT_TRADED: &str = "it_traded";
const NOT_TRADED: &str = "not_traded";
const ONE_WITH_TIME: &str = "one_with_time";
const NO_SIDE_JUDGED: Sides = [None, None];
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

type Lacks = Vec<(&'static str, &'static str)>;

fn lacks(parts: &Parts) -> Lacks {
    let of = [
        ("why.volatility", parts.volatility, ONE_WITH_TIME),
        ("why.smile", parts.smile, ONE_WITH_TIME),
        ("why.to", parts.changed, NOT_TRADED),
        ("why.left_over", parts.left_over, NOT_TRADED),
    ];
    let lacking = of.into_iter().filter(|(_, part, _)| part.is_none());
    lacking.map(|(name, _, reason)| (name, reason)).collect()
}

fn why(read: &Read<'_>, legs: &[Contract]) -> Result<(Value, Lacks), &'static str> {
    let drawn;
    let (parts, from, no_reading) = match read.on()? {
        On::Line(line) => {
            drawn = line.why(legs, read.minute);
            (drawn.as_slice(), line.price(legs, 0), HALTED)
        }
        On::Real(there) => {
            let from = traded(read.known, legs);
            (there.why.as_slice(), from, NOT_TRADED)
        }
    };
    let last = parts.last().copied().flatten().ok_or(no_reading)?;
    let from = from.ok_or(no_reading)?;
    let each = |of: fn(&Parts) -> Option<i64>| {
        let told = parts.iter().map(|parts| parts.as_ref().and_then(of));
        told.collect::<Vec<Option<i64>>>()
    };
    let told = json!({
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
    });
    Ok((told, lacks(&last)))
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
    fn now(read: &Read<'_>, known: &Known, legs: &[Contract]) -> Self {
        let steps = read.steps(known);
        let formula = |of: &Contract| steps.by_the_formula(*of);
        let step = strike_step(read);
        let moved = |sign: f64| over(legs, |leg| steps.moved(*leg, sign * step?).held);
        let in_an_hour = an_hour_of_trading_after(read, known.second());
        Self {
            spot: known.moment().index,
            price: match known.second() == read.known.second() {
                true => read.lines[0].price(legs, 0),
                false => traded(known, legs),
            },
            yearly: legs.first().and_then(formula).map(|(yearly, _)| yearly),
            delta: over(legs, |leg| Some(formula(leg)?.1.delta)),
            gamma: over(legs, |leg| Some(formula(leg)?.1.gamma)),
            theta: over(legs, |leg| steps.takes(*leg, in_an_hour?)).map(|taken| -taken),
            vega: over(legs, |leg| steps.by_a_point(*leg)),
            up: moved(1.0),
            down: moved(-1.0),
        }
    }

    fn on_a_line(read: &Read<'_>, legs: &[Contract], line: &Line<'_>) -> Option<Self> {
        let stood = legs.iter().map(|leg| line.stood(*leg, read.minute));
        let stood = stood.collect::<Option<Vec<Stood>>>()?;
        let ends = read.known.second() + read.minute as u64 * MINUTE;
        let in_an_hour = an_hour_of_trading_after(read, ends);
        let behind = &read.shown.setting.start.behind;
        let theta = over(legs, |leg| {
            let until = (*leg, in_an_hour?);
            line.pricer.takes(behind, until, (line.path, read.minute))
        });
        let step = strike_step(read);
        let moved = |sign: f64| over(&stood, |leg| leg.moved(sign * step?));
        Some(Self {
            spot: stood.first()?.spot,
            price: line.price(legs, read.minute),
            yearly: stood.first().map(|stood| stood.yearly),
            delta: over(&stood, |leg| Some(leg.greeks()?.delta)),
            gamma: over(&stood, |leg| Some(leg.greeks()?.gamma)),
            theta: theta.map(|taken| -taken),
            vega: over(&stood, Stood::by_a_point),
            up: moved(1.0),
            down: moved(-1.0),
        })
    }

    fn told(&self) -> Value {
        let mut missing = Map::from_iter([("with_the_smile".to_string(), json!(NOT_PASSED))]);
        if self.theta.is_none() {
            missing.insert("theta_next_hour".to_string(), json!(PAST_THE_EXPIRY));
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

fn greeks(read: &Read<'_>, legs: &[Contract]) -> Value {
    let mut missing = Map::new();
    if let Some(reason) = added_line(read.picture) {
        missing.insert("lines.added".to_string(), json!(reason));
    }
    let real = match &read.real.there {
        Ok(there) => json!(Greeks::now(read, &there.known, legs).told()),
        Err(reason) => {
            missing.insert("lines.real".to_string(), json!(reason));
            Value::Null
        }
    };
    let none = [(ADDED, Value::Null), (REAL, real)];
    let none = none.map(|(name, value)| (name.to_string(), value));
    let mut lines = Map::from_iter(none);
    for line in &read.lines {
        let name = line.name;
        let told = Greeks::on_a_line(read, legs, line);
        if told.is_none() {
            missing.insert(format!("lines.{name}"), json!(HALTED));
        }
        let told = told.map(|greeks| greeks.told());
        lines.insert(name.to_string(), json!(told));
    }
    json!({
        "picture": Greeks::now(read, read.known, legs).told(),
        "lines": lines,
        "missing": missing,
    })
}

fn smile(read: &Read<'_>) -> Result<Value, &'static str> {
    let on = read.on()?;
    let there = match &on {
        On::Line(line) => line.pricer.moment(line.path, read.minute).ok_or(HALTED)?,
        On::Real(there) => there.known.moment(),
    };
    if there.settling.share() < 1.0 {
        return Err(SETTLING);
    }
    let calls = read.known.prices().strikes.iter().map(|strike| Contract {
        side: Side::Call,
        strike: *strike,
    });
    let is_beyond = |call: &Contract| read.lines[0].pricer.is_beyond(call.strike);
    let calls: Vec<Contract> = calls.filter(|call| !is_beyond(call)).collect();
    let points = |yearly: &dyn Fn(Contract) -> Option<f64>| {
        let point = |call: &Contract| {
            let yearly = yearly(*call).map(to_millionths);
            json!({"strike_paise": to_paise(call.strike), "iv": yearly})
        };
        calls.iter().map(point).collect::<Vec<Value>>()
    };
    let by_the_formula = |known: &Known, call: Contract| {
        let formula = read.steps(known).by_the_formula(call);
        formula.map(|(yearly, _)| yearly)
    };
    Ok(json!({
        "start": points(&|call| by_the_formula(read.known, call)),
        "there": points(&|call| match &on {
            On::Line(line) => line.stood(call, read.minute).map(|stood| stood.yearly),
            On::Real(there) => by_the_formula(&there.known, call),
        }),
    }))
}

fn table(read: &Read<'_>, legs: &[Contract]) -> Result<Value, &'static str> {
    let on = read.on()?;
    let behind = &read.shown.setting.start.behind;
    let tables = legs.iter().map(|leg| match &on {
        On::Line(line) => on_a_line(line.pricer, *leg, (line.path, read.minute)),
        On::Real(there) => on_the_day(&there.known, behind, &read.rule, *leg),
    });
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

fn range(read: &Read<'_>, legs: &[Contract]) -> Result<Value, &'static str> {
    let On::Line(line) = read.on()? else {
        return Err(IT_TRADED);
    };
    let behind = &read.shown.setting.start.behind;
    let line = line.paths.only(&[line.path]);
    let ends = Ends::follow((read.known, behind), read.rule, &line).map_err(NoEnds::name)?;
    let prices = ends.at(legs, read.minute).map_err(NoEnds::name)?;
    Ok(json!({"by_the_rule_s_range_paise": prices.map(shown_paise)}))
}

fn moved_against_priced(read: &Read<'_>) -> Result<Value, &'static str> {
    let behind = &read.shown.setting.start.behind;
    let levels = match read.on()? {
        On::Line(line) => line.paths.spots().path(line.path),
        On::Real(there) => {
            let minutes = (read.known.second()..=there.known.second()).step_by(MINUTE as usize);
            let level = |ends| {
                there
                    .known
                    .index()
                    .at(ends)
                    .map_or(f32::NAN, |level| level as f32)
            };
            minutes.map(level).collect()
        }
    };
    let found = priced_in(read.known, behind, &levels);
    let found = found.map_err(|why| why.name())?;
    let hundredths = |value: f64| (value * PERCENT).round() / PERCENT;
    Ok(json!({
        "priced_percent": hundredths(found.priced * PERCENT),
        "moved_percent": hundredths(found.moved * PERCENT),
        "times": hundredths(found.times()),
    }))
}

fn answer(read: &Read<'_>, named: &Named) -> Value {
    let steps = read.steps(read.known);
    let legs = named.legs.as_slice();
    let day = read.known.day();
    let index = read.installed.ground.index().name();
    let lot = lot_size_in_force(&named.lots, index, InstrumentKind::IndexOption, day.expiry);
    let why = why(read, legs);
    let lacking = why.iter().flat_map(|(_, lacking)| lacking);
    let lacking = lacking.map(|(name, reason)| (name.to_string(), json!(reason)));
    let mut missing: Map<String, Value> = lacking.collect();
    let mut told = |name: &str, found: Result<Value, &'static str>| {
        found.unwrap_or_else(|reason| {
            missing.insert(name.to_string(), json!(reason));
            Value::Null
        })
    };
    let why = told("why", why.map(|(told, _)| told));
    let smile = told("smile", smile(read));
    let peak = read.real.peak.map(|peak| peak.answer(NO_SIDE_JUDGED));
    let peak = told("peak", peak);
    let priced = told("priced_in", moved_against_priced(read));
    let table = told("table", table(read, legs));
    let range = told("range", range(read, legs));
    json!({
        "version": read.shown.version,
        "line": read.line_name(),
        "ts": read.ts(),
        "contract": named.contract,
        "strike_paise": legs.first().map(|leg| to_paise(leg.strike)),
        "lot_units": lot.map(|lot| lot.lot_size),
        "why": why,
        "time": time_alone(read, &steps, legs),
        "greeks": greeks(read, legs),
        "peak": peak,
        "smile": smile,
        "priced_in": priced,
        "table": table,
        "range": range,
        "missing": missing,
    })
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
    let legs = legs_of(&drawn.shown.picture.known, &contract)?;
    let named = Named {
        legs: legs.clone(),
        contract,
        lots,
    };
    let answered = drawn.read(legs, move |read| Ok(answer(read, &named)));
    answered.await.map(Json)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/what_if_reading.rs"]
mod tests;
