use crate::whatif::cells::priced;
use crate::whatif::cut::{Cut, Prices, cut};
use crate::whatif::days::{Day, TradingDays};
use crate::whatif::form::{Shape, Way};
use crate::whatif::judge::{
    Contract, FIRST_START, JUDGED_WITHIN, Judged, Missed, Timed, add_missed, contracts,
};
use crate::whatif::make::least;
use crate::whatif::measure::LeftOut;
use crate::whatif::numbers::Numbers;
use crate::whatif::past_day::NightKind;
use crate::whatif::redraw::SEED;
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::Minutes;
use serde_json::{Value, json};
use std::fmt::Write;
use time::Date;

#[derive(Debug, Clone)]
pub struct Evening {
    pub(super) day: Day,
    pub(super) cut: Cut,
    pub(super) prices: Prices,
    pub(super) timed: Timed,
}

#[derive(Debug, Clone)]
pub struct Morning {
    pub(super) day: Day,
    pub(super) second: u64,
    pub(super) minutes: Minutes,
    pub(super) prices: Prices,
}

impl Evening {
    pub fn next<'a>(&self, mornings: &'a [Morning], trading: &TradingDays) -> Option<&'a Morning> {
        let next = trading.after(self.day.date)?;
        let same =
            |morning: &&Morning| morning.day.date == next && morning.day.expiry == self.day.expiry;
        mornings.iter().find(same)
    }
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
    pub missed: Missed,
    pub errors: [f64; 2],
    pub curve: Vec<f32>,
}

pub fn evening(day: &Judged) -> Option<Evening> {
    let close = day.hours.close;
    Some(Evening {
        day: day.day,
        cut: day.cut(close).ok()?,
        prices: day.prices(close)?.clone(),
        timed: day.timed().clone(),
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
    let of = |evening: &Evening| night(evening, evening.next(mornings, trading)?, numbers);
    evenings.iter().filter_map(of).collect()
}

pub fn ends_of_the_night<'a>(
    date: Date,
    is_judged: impl Fn(Date) -> bool,
    (evenings, mornings): (&'a [Evening], &'a [Morning]),
    trading: &TradingDays,
) -> Result<(&'a Evening, &'a Morning), &'static str> {
    if !trading.after(date).is_some_and(is_judged) {
        return Err("next_day_not_judged");
    }
    let evening = evenings.iter().find(|evening| evening.day.date == date);
    let evening = evening.ok_or("no_smile_at_the_close")?;
    let morning = evening.next(mornings, trading);
    Ok((evening, morning.ok_or("no_frame_at_09_20")?))
}

pub fn nights_left_out(
    looked: &[(Date, usize)],
    ends: (&[Evening], &[Morning]),
    nights: &[Night],
    trading: &TradingDays,
) -> LeftOut {
    let is_judged = |next: Date| looked.iter().any(|(date, _)| *date == next);
    let reason = |date: Date| {
        let ends = ends_of_the_night(date, is_judged, ends, trading);
        ends.err().unwrap_or("no_option_at_09_20")
    };
    let held = |date: Date| nights.iter().any(|night| night.date == date);
    looked
        .iter()
        .filter(|(date, days_left)| *days_left > 0 && !held(*date))
        .map(|(date, _)| (*date, reason(*date).to_string()))
        .collect()
}

fn night(evening: &Evening, morning: &Morning, numbers: &Numbers) -> Option<Night> {
    let to = evening.timed.moment(&morning.minutes, morning.second)?;
    let ahead = Ahead::new(&evening.cut, to);
    let (mut held, lost) = contracts(&evening.cut, &ahead, &evening.prices, &morning.prices);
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
        missed: lost
            .named()
            .map(|(reason, count)| (reason.to_string(), count))
            .collect(),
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
            let curves: Vec<_> = held.iter().map(|night| (1.0, &night.curve[..])).collect();
            if held.is_empty() {
                continue;
            }
            let count = held.len() as f64;
            let mean = |part: &dyn Fn(&Night) -> f64| {
                held.iter().map(|night| part(night)).sum::<f64>() / count
            };
            let mut missed = Missed::new();
            for night in &held {
                add_missed(&mut missed, &night.missed);
            }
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
                "missed": missed,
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
