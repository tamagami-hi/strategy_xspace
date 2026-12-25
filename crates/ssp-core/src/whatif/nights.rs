use crate::whatif::average::Moment;
use crate::whatif::cells::priced;
use crate::whatif::clock::{Clock, NightKind};
use crate::whatif::cut::{Cut, Prices, cut};
use crate::whatif::days::{Day, TradingDays};
use crate::whatif::form::{Shape, Way};
use crate::whatif::judge::{Contract, FIRST_START, JUDGED_WITHIN, Judged, contracts};
use crate::whatif::make::least;
use crate::whatif::numbers::Numbers;
use crate::whatif::redraw::SEED;
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::Minutes;
use serde_json::{Value, json};
use std::fmt::Write;
use time::Date;

#[derive(Debug, Clone)]
pub struct Evening {
    day: Day,
    cut: Cut,
    prices: Prices,
    clock: Clock,
    rate_and_expiry: (f64, u64),
}

#[derive(Debug, Clone)]
pub struct Morning {
    day: Day,
    second: u64,
    minutes: Minutes,
    prices: Prices,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Night {
    pub date: Date,
    pub next: Date,
    pub kind: NightKind,
    pub way: Way,
    pub days_left: usize,
    pub movement: f64,
    pub usual_days: f64,
    pub height: f64,
    pub height_next: Option<f64>,
    pub options: usize,
    pub errors: [f64; 2],
    pub curve: Vec<f32>,
}

pub fn evening(day: &Judged) -> Option<Evening> {
    let close = day.hours.close;
    Some(Evening {
        day: day.day,
        cut: day.cut(close).ok()?,
        prices: day.prices(close)?.clone(),
        clock: day.clock().clone(),
        rate_and_expiry: day.rate_and_expiry(),
    })
}

pub fn morning(day: &Judged) -> Option<Morning> {
    let second = day.hours.open + FIRST_START;
    Some(Morning {
        day: day.day,
        second,
        minutes: day.minutes.clone(),
        prices: day.prices(second)?.clone(),
    })
}

pub fn nights(
    evenings: &[Evening],
    mornings: &[Morning],
    trading: &TradingDays,
    numbers: &Numbers,
) -> Vec<Night> {
    let of = |evening: &Evening| {
        let next = trading.after(evening.day.date)?;
        let same = |morning: &&Morning| {
            morning.day.date == next && morning.day.expiry == evening.day.expiry
        };
        night(evening, mornings.iter().find(same)?, numbers)
    };
    evenings.iter().filter_map(of).collect()
}

fn night(evening: &Evening, morning: &Morning, numbers: &Numbers) -> Option<Night> {
    let to = Moment::at(
        &evening.clock,
        &morning.minutes,
        evening.rate_and_expiry,
        morning.second,
    )?;
    let ahead = Ahead::new(&evening.cut, to);
    let (mut held, _) = contracts(&evening.cut, &ahead, &evening.prices, &morning.prices);
    held.retain(|contract| contract.distance <= JUDGED_WITHIN);
    if held.is_empty() {
        return None;
    }
    let error = |rule: Rule| {
        let off = |contract: &Contract| (priced(&ahead, contract, rule) - contract.real).abs();
        held.iter().map(off).sum::<f64>() / held.len() as f64
    };
    let nodes = numbers.nodes.iter();
    Some(Night {
        date: evening.day.date,
        next: morning.day.date,
        kind: NightKind::between(evening.day.date, morning.day.date),
        way: Way::of(evening.cut.moment.index, to.index),
        days_left: evening.day.days_left,
        movement: ahead.movement(),
        usual_days: ahead.usual_days(),
        height: evening.cut.height,
        height_next: cut(&morning.prices, to).ok().map(|cut| cut.height),
        options: held.len(),
        errors: [error(Rule::Moves), error(Rule::Keeps)],
        curve: nodes
            .map(|dial| error(Shape::Height.rule(*dial)) as f32)
            .collect(),
    })
}

pub fn nights_json(nights: &[Night], numbers: &Numbers) -> Value {
    let values: Vec<[f64; 2]> = numbers.nodes.iter().map(|dial| [*dial, 0.0]).collect();
    let mut rows = Vec::new();
    for kind in NightKind::ALL {
        for way in Way::ALL {
            let asked = |night: &&Night| night.kind == kind && night.way == way;
            let held: Vec<&Night> = nights.iter().filter(asked).collect();
            let curves: Vec<&[f32]> = held.iter().map(|night| &night.curve[..]).collect();
            if held.is_empty() {
                continue;
            }
            let count = held.len() as f64;
            let mean = |part: &dyn Fn(&Night) -> f64| {
                held.iter().map(|night| part(night)).sum::<f64>() / count
            };
            let seed = SEED ^ (kind as u64 * 2 + way as u64);
            let found = least(&curves, &values, numbers.redraws, seed);
            let dial = found.as_ref().map(|found| found.values[0]);
            let at = dial.and_then(|dial| numbers.nodes.iter().position(|node| *node == dial));
            rows.push(json!({
                "kind": kind.name(),
                "side": way.name(),
                "nights": held.len(),
                "gap_in_usual_days": mean(&|night| night.usual_days),
                "gap_root_mean_square": mean(&|night| night.usual_days.powi(2)).sqrt(),
                "dial": dial,
                "range": found.as_ref().and_then(|found| found.ranges.first()),
                "inside": found.as_ref().map(|found| found.inside),
                "dial_error": at.map(|at| mean(&|night| f64::from(night.curve[at]))),
                "m": mean(&|night| night.errors[0]),
                "k": mean(&|night| night.errors[1]),
            }));
        }
    }
    Value::Array(rows)
}

pub fn nights_csv(nights: &[Night]) -> String {
    let mut text = String::from(
        "date,next,kind,side,days_left,index_move,usual_days,height,height_next,options,m,k\n",
    );
    for night in nights {
        let next = night.height_next.map(|height| format!("{height:.8}"));
        let written = writeln!(
            text,
            "{},{},{},{},{},{:.8},{:.6},{:.8},{},{},{:.6},{:.6}",
            night.date,
            night.next,
            night.kind.name(),
            night.way.name(),
            night.days_left,
            night.movement,
            night.usual_days,
            night.height,
            next.unwrap_or_default(),
            night.options,
            night.errors[0],
            night.errors[1],
        );
        debug_assert!(written.is_ok());
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/nights.rs"]
mod tests;
