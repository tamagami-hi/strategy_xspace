use super::added_line;
use super::line::to_paise;
use super::ranked::Closest;
use crate::http::error::ApiError;
use crate::http::replays::refused;
use crate::replay::grid::MILLIS;
use crate::replay::whatif::engine::{AN_HOUR_SECONDS, Chart, NOT_LISTED, Of, Picture};
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::shelf::View;
use serde_json::{Map, Value, json};
use ssp_core::whatif::cloud::Edges;
use ssp_core::whatif::lines::{Reached, Row, row};
use ssp_core::whatif::picture::{LINES, near_the_forward};
use ssp_core::whatif::pivots::{Pivots, to_the_step};
use ssp_core::whatif::price::shown_paise;
use ssp_core::whatif::spot::MINUTE;
use ssp_core::whatif::turns::{Counted, DaysThatTurn, HARD_LEG};

pub(super) const ADDED: &str = "added";
const HALTED: &str = "halted";
const UNPRICED: &str = "a_path_without_a_price";
const FURTHER_APART: &str = "further_apart_than_95_of_100_days";
const PAISE: f64 = 100.0;
const MILLIONTHS: f64 = 1_000_000.0;
const PERCENT: f64 = 100.0;
const THOUSANDTHS: f64 = 1_000.0;
const ENOUGH_TURNED: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Level,
    Premium,
    Volatility,
}

fn name_of(of: Of) -> (String, Unit) {
    match of {
        Of::Spot => ("spot".to_string(), Unit::Level),
        Of::FuturesGap => ("futures_gap".to_string(), Unit::Level),
        Of::AtmIv => ("atm_iv".to_string(), Unit::Volatility),
        Of::AtmStraddle => ("atm_straddle".to_string(), Unit::Premium),
        Of::HeldStraddle => ("held_straddle".to_string(), Unit::Premium),
        Of::Call(strike) => (format!("ce:{strike}"), Unit::Premium),
        Of::Put(strike) => (format!("pe:{strike}"), Unit::Premium),
        Of::Straddle(strike) => (format!("straddle:{strike}"), Unit::Premium),
    }
}

pub(super) fn to_millionths(value: f64) -> f64 {
    (value * MILLIONTHS).round() / MILLIONTHS
}

pub(super) fn in_steps(rupees: f64) -> i64 {
    to_the_step(rupees * PAISE)
}

fn to_thousandths(value: f64) -> f64 {
    (value * THOUSANDTHS).round() / THOUSANDTHS
}

impl Unit {
    fn whole(self, value: f32) -> Option<i64> {
        let value = f64::from(value);
        value.is_finite().then(|| match self {
            Self::Level => to_the_step(value * PAISE),
            Self::Premium => shown_paise(value),
            Self::Volatility => (value * MILLIONTHS).round() as i64,
        })
    }

    pub fn all(self, values: &[f32]) -> Vec<Option<i64>> {
        values.iter().map(|value| self.whole(*value)).collect()
    }

    fn exact(self, value: f32) -> f64 {
        let times = match self {
            Self::Volatility => MILLIONTHS,
            Self::Level | Self::Premium => PAISE,
        };
        to_thousandths(f64::from(value) * times)
    }
}

fn at(second: u64, minute: usize) -> u64 {
    (second + minute as u64 * MINUTE) * MILLIS
}

fn table(unit: Unit, second: u64, row: &Row) -> Value {
    let reached = |reached: Reached| json!({"paise": unit.whole(reached.level), "ts": at(second, reached.minute)});
    json!({
        "start_paise": unit.whole(row.start),
        "close_paise": unit.whole(row.close),
        "lowest": reached(row.lowest),
        "highest": reached(row.highest),
    })
}

fn tables(second: u64, spot: &Chart, straddle: Option<&Chart>) -> Vec<Value> {
    let of = |name: &str, levels: &[f32], premium: Option<&Vec<f32>>| {
        let levels = row(levels)?;
        let change = f64::from(levels.close) / f64::from(levels.start) - 1.0;
        let premium = premium.and_then(|premium| row(premium));
        let mut held = table(Unit::Level, second, &levels);
        held["line"] = json!(name);
        held["change_percent"] = json!((change * PERCENT * PERCENT).round() / PERCENT);
        held["largest_within_an_hour_paise"] = json!(Unit::Level.whole(levels.within_an_hour));
        held["straddle"] = json!(premium.map(|row| table(Unit::Premium, second, &row)));
        Some(held)
    };
    let three = LINES.iter().enumerate().map(|(line, name)| {
        let premium = straddle.map(|straddle| &straddle.lines[line]);
        of(name, &spot.lines[line], premium)
    });
    let added = spot.added.as_ref().map(|levels| {
        let premium = straddle.and_then(|straddle| straddle.added.as_ref());
        of(ADDED, levels, premium)
    });
    three.chain(added).flatten().collect()
}

fn pivots(picture: &Picture, pivots: &Pivots) -> Value {
    let (known, open) = (&picture.known, picture.known.hours().open);
    let minutes = known.index().within(open, known.second());
    let levels = minutes.map(|(_, level)| level);
    let levels = known.index().opened(open).into_iter().chain(levels);
    let seen: Vec<f64> = levels.map(|level| level * PAISE).collect();
    let lowest = seen.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = seen.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let held = pivots.levels.iter().map(|(name, paise)| {
        json!({
            "name": name,
            "paise": to_the_step(*paise),
            "passed": lowest <= *paise && *paise <= highest,
            "reached_by": null,
        })
    });
    json!({
        "session": pivots.session.to_string(),
        "levels": held.collect::<Vec<Value>>(),
        "missing": {"reached_by": "paths_not_judged_yet"},
    })
}

fn drawn(name: &str, unit: Unit, chart: &Chart) -> Value {
    let (edges, grid) = (&chart.edges, &chart.grid);
    let lines = LINES.iter().zip(&chart.lines);
    let lines = lines.map(|(line, values)| json!({"line": line, "values": unit.all(values)}));
    let added = chart.added.as_ref();
    let added = added.map(|values| json!({"line": ADDED, "values": unit.all(values)}));
    let counts: Vec<&[u16]> = grid.counts.iter().map(|row| row.as_slice()).collect();
    json!({
        "of": name,
        "edges": {"lower": unit.all(&edges.lower), "upper": unit.all(&edges.upper)},
        "bands": bands(unit, edges),
        "middle": unit.all(&edges.middle),
        "lines": lines.chain([json!(added)]).collect::<Vec<Value>>(),
        "grid": {
            "from": unit.exact(grid.from),
            "step": unit.exact(grid.step),
            "counts": counts,
            "beyond": grid.beyond,
        },
        "beyond_traded_strikes": chart.beyond,
        "without_a_price": chart.without,
        "pivots": null,
    })
}

fn bands(unit: Unit, edges: &Edges) -> Value {
    let [nine_in_ten, half] = &edges.inner;
    let of = |[lower, upper]: &[Vec<f32>; 2]| json!({"lower": unit.all(lower), "upper": unit.all(upper)});
    json!({"nine_in_ten": of(nine_in_ten), "half": of(half)})
}

fn undrawn(name: &str, reason: &str) -> Value {
    json!({
        "of": name,
        "edges": {"lower": [], "upper": []},
        "bands": {"nine_in_ten": {"lower": [], "upper": []}, "half": {"lower": [], "upper": []}},
        "middle": [],
        "lines": [null, null, null, null],
        "grid": null,
        "beyond_traded_strikes": false,
        "without_a_price": 0,
        "pivots": null,
        "missing": {"values": reason},
    })
}

fn open_edges(edges: &Edges, halted: usize) -> Map<String, Value> {
    let reason = match halted {
        0 => UNPRICED,
        _ => HALTED,
    };
    let edges = [
        ("edges.lower", &edges.lower),
        ("edges.middle", &edges.middle),
        ("edges.upper", &edges.upper),
    ];
    let is_open = |edge: &[f32]| edge.iter().any(|level| !level.is_finite());
    let open = edges.into_iter().filter(|(_, edge)| is_open(edge));
    open.map(|(name, _)| (name.to_string(), json!(reason)))
        .collect()
}

fn chart_of(view: &View, of: Of) -> Result<Value, ApiError> {
    let (name, unit) = name_of(of);
    let found = |of: Of| {
        let held = view.charts.iter().find(|(held, _)| *held == of);
        held.map(|(_, chart)| chart)
    };
    let chart = match found(of) {
        Some(Ok(chart)) => chart,
        Some(Err(reason)) if *reason == NOT_LISTED => {
            let problem = format!("{name} is not on the day's chain");
            return Err(refused("of", &problem));
        }
        Some(Err(reason)) => return Ok(undrawn(&name, reason)),
        None => return Err(ApiError::internal(format!("{name} was not drawn"))),
    };
    let mut held = drawn(&name, unit, chart);
    let (setting, picture) = (&view.shown.setting, &view.shown.picture);
    let mut missing = Map::new();
    if let Some(reason) = added_line(picture) {
        missing.insert("lines.added".to_string(), json!(reason));
    }
    if of == Of::Spot {
        let straddle = found(Of::HeldStraddle).and_then(|chart| chart.as_deref().ok());
        held["tables"] = json!(tables(picture.known.second(), chart, straddle));
        held["held_strike_paise"] = json!(near_the_forward(&picture.known).map(to_paise));
        match &setting.start.pivots {
            Some(levels) => held["pivots"] = pivots(picture, levels),
            None => {
                missing.insert("pivots".to_string(), json!("day_before_not_held"));
            }
        }
    }
    missing.extend(open_edges(&chart.edges, picture.paths.halted));
    held["missing"] = Value::Object(missing);
    Ok(held)
}

fn turned(second: u64, counted: &Counted) -> Value {
    let mut minutes = counted.turned_at.clone();
    minutes.sort_unstable();
    let count = minutes.len();
    let place = |share: usize| at(second, minutes[(count * share / 100).min(count - 1)]);
    let when = (count >= ENOUGH_TURNED)
        .then(|| json!({"middle_ts": place(50), "from_ts": place(5), "to_ts": place(95)}));
    json!({"count": counted.turned(), "of": counted.of, "turn_ts": when})
}

fn turns(picture: &Picture, found: &DaysThatTurn) -> Value {
    let known = &picture.known;
    let [down, up] = &found.paths.ways;
    let [past_down, past_up] = &found.past_days.ways;
    let past = |counted: &Counted| json!({"count": counted.turned(), "of": counted.of});
    let few = [down, up].map(|counted| counted.turned() < ENOUGH_TURNED);
    let mut missing = json!({"premiums": "after_a_turn_not_passed"});
    if few.contains(&true) {
        missing["turn_ts"] = json!("fewer_than_100_paths");
    }
    let size = |size: f64| size.is_finite().then(|| to_thousandths(size));
    let [on_the_paths, on_past_days] = found.sizes.map(size);
    if on_past_days.is_none() {
        missing["moves_beside_a_usual_day"] = json!("no_past_run");
    }
    json!({
        "until_ts": at(known.hours().open, found.until),
        "least_leg_percent": to_thousandths(HARD_LEG * found.usual * PERCENT),
        "on_the_paths": {
            "down_and_up": turned(known.second(), down),
            "up_and_down": turned(known.second(), up),
            "either_way": found.paths.either,
        },
        "on_past_days": {
            "down_and_up": past(past_down),
            "up_and_down": past(past_up),
            "either_way": found.past_days.either,
        },
        "moves_beside_a_usual_day": {
            "on_the_paths": on_the_paths,
            "on_past_days": on_past_days,
        },
        "premiums": null,
        "missing": missing,
    })
}

fn ago(view: &View) -> Value {
    let now = view.shown.picture.known.second();
    let from = view.ago.keys().next().map(|first| first + AN_HOUR_SECONDS);
    let from = from.filter(|from| *from <= now);
    let minutes = from.map(|from| (from..=now).step_by(MINUTE as usize));
    let minutes: Vec<u64> = minutes.into_iter().flatten().collect();
    let side = |side: usize| {
        let edges = |minute: &u64| view.ago.get(&(minute - AN_HOUR_SECONDS));
        let whole = |minute| edges(minute).and_then(|edges| Unit::Level.whole(edges[side]));
        minutes.iter().map(whole).collect::<Vec<Option<i64>>>()
    };
    json!({
        "after_ms": AN_HOUR_SECONDS * MILLIS,
        "from_ts": from.map(|from| from * MILLIS),
        "lower": side(0),
        "upper": side(1),
    })
}

fn halted(picture: &Picture) -> Value {
    let paths = &picture.paths;
    let from = paths.first_halt();
    let from = from.map(|minute| at(picture.known.second(), minute));
    json!({"paths": paths.halted, "from_ts": from})
}

fn expected(picture: &Picture) -> Value {
    let hundredths = |value: f64| (value * PERCENT * PERCENT).round() / PERCENT;
    let (found, mut missing) = (&picture.expected, Map::new());
    if let Err(why) = found {
        missing.insert("options_average_percent".to_string(), json!(why.name()));
        missing.insert("paths_average_percent".to_string(), json!(why.name()));
    }
    let further = found.and_then(|found| found.further_apart);
    if let Err(why) = further {
        missing.insert(FURTHER_APART.to_string(), json!(why.name()));
    }
    json!({
        "options_average_percent": found.ok().map(|found| hundredths(found.options)),
        "paths_average_percent": found.ok().map(|found| hundredths(found.paths)),
        FURTHER_APART: further.ok(),
        "missing": missing,
    })
}

pub(super) fn answer(
    (view, closest): (&View, Option<&Closest<'_>>),
    installed: &Installed,
    asked: &[Of],
) -> Result<Value, ApiError> {
    let picture = &view.shown.picture;
    let known = &picture.known;
    let charts = asked.iter().map(|of| chart_of(view, *of));
    let mut charts = charts.collect::<Result<Vec<Value>, ApiError>>()?;
    for (chart, of) in charts.iter_mut().zip(asked) {
        let ranked = closest.map(|closest| closest.on(installed, *of, name_of(*of).1));
        chart["ranked"] = json!(ranked);
    }
    let first = view.first.as_ref().map(|first| {
        json!({
            "minute_ts": first.second * MILLIS,
            "lower": Unit::Level.all(&first.lower),
            "upper": Unit::Level.all(&first.upper),
        })
    });
    let missing = match &picture.turns {
        Ok(_) => json!({}),
        Err(why) => json!({"turns": why.name()}),
    };
    Ok(json!({
        "version": view.shown.version,
        "minute_ts": known.second() * MILLIS,
        "closes_ts": known.hours().close * MILLIS,
        "step_ms": MINUTE * MILLIS,
        "minutes": picture.paths.minutes(),
        "paths": picture.paths.count,
        "charts": charts,
        "first": first,
        "ago": ago(view),
        "expected": expected(picture),
        "halted": halted(picture),
        "ranked": closest.map(Closest::told),
        "turns": picture.turns.as_ref().ok().map(|found| turns(picture, found)),
        "explained": picture.explained,
        "missing": missing,
    }))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/what_if_picture.rs"]
mod tests;
