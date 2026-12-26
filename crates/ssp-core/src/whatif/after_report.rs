use crate::whatif::after::{AfterDay, AfterMove, JUDGED_LATER, LATER, Later, Options, Since};
use crate::whatif::errors::Priced;
use crate::whatif::form::Way;
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::limits::Limits;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::report::time_of;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::fmt::Write;
use time::Date;

const ABOUT: &str = "after a fast move, the real premiums against the rule's with the dials of the \
    years before, the index's real way fed in; off_by is the rule's sum less the real one, over \
    the real time value for near options and over the real sum for far ones, so above nothing the \
    rule is too dear; it judges puts after falls and calls after rises, 30 and 60 minutes after \
    the furthest point; that point is known only afterwards, so the same is shown from the first \
    minute at which the move was fast; left_over is the logarithm of the real height of \
    volatility over the rule's: below nothing, volatility fell further than the rule says";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
    TooFewDays,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub way: Way,
    pub options: Options,
    pub since: Since,
    pub minutes: u64,
    pub days: usize,
    pub off_by: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub needed: f64,
    pub judges: bool,
    pub outcome: Outcome,
}

fn moves(days: &[AfterDay], way: Way) -> impl Iterator<Item = (&AfterDay, &AfterMove)> {
    let held = days
        .iter()
        .flat_map(|day| day.moves.iter().map(move |held| (day, held)));
    held.filter(move |(_, held)| held.way == way)
}

fn later(held: &AfterMove, since: Since, minutes: u64) -> Option<&Later> {
    let wanted = |later: &&Later| (later.since, later.minutes) == (since, minutes);
    held.later.iter().find(wanted)
}

fn measured_by(options: Options, sums: &Priced) -> f64 {
    match options.are_near() {
        true => sums.time_value,
        false => sums.real,
    }
}

pub fn checks(days: &[AfterDay], limits: &Limits, redraws: usize) -> Vec<Check> {
    let mut found = Vec::new();
    for way in Way::ALL {
        for since in Since::ALL {
            for minutes in LATER {
                for options in Options::ALL {
                    let sums = moves(days, way).filter_map(|(_, held)| {
                        let sums = later(held, since, minutes)?.options.get(&options)?;
                        let off = sums.predicted.first()? - sums.real;
                        Some([off, measured_by(options, sums)])
                    });
                    let sums: Vec<[f64; 2]> = sums.collect();
                    let seed = SEED ^ found.len() as u64;
                    let off_by = over(&sums, |_| 1.0);
                    let needed = match options.are_near() {
                        true => limits.near_options,
                        false => limits.far_options,
                    };
                    let within = off_by.is_some_and(|off_by| off_by.abs() <= needed);
                    found.push(Check {
                        way,
                        options,
                        since,
                        minutes,
                        days: sums.len(),
                        off_by,
                        range: ranged(sums.len(), redraws, seed, |count| over(&sums, count)),
                        needed,
                        judges: since == Since::Furthest
                            && JUDGED_LATER.contains(&minutes)
                            && options.follow(way),
                        outcome: match (sums.len() < limits.least_days, within) {
                            (true, _) => Outcome::TooFewDays,
                            (false, true) => Outcome::Passed,
                            (false, false) => Outcome::Failed,
                        },
                    });
                }
            }
        }
    }
    found
}

fn over(sums: &[[f64; 2]], count: impl Fn(usize) -> f64) -> Option<f64> {
    let days = sums.iter().enumerate();
    let (off, by) = days.fold((0.0, 0.0), |(off, by), (at, day)| {
        (off + count(at) * day[0], by + count(at) * day[1])
    });
    (by > 0.0).then(|| off / by)
}

fn ranged(
    days: usize,
    redraws: usize,
    seed: u64,
    read: impl Fn(&dyn Fn(usize) -> f64) -> Option<f64>,
) -> Option<[f64; 2]> {
    let mut found = Vec::new();
    drawn(days, redraws, seed, |counts| {
        found.extend(read(&|at| f64::from(counts[at])));
    });
    middle_90(found)
}

pub fn side_s(checks: &[Check], way: Way) -> Outcome {
    let judging = checks
        .iter()
        .filter(|check| check.judges && check.way == way);
    let outcomes: Vec<Outcome> = judging.map(|check| check.outcome).collect();
    let is = |outcome: Outcome| outcomes.contains(&outcome);
    match (is(Outcome::Failed), is(Outcome::TooFewDays)) {
        (true, _) => Outcome::Failed,
        (false, true) => Outcome::TooFewDays,
        (false, false) => Outcome::Passed,
    }
}

fn side_by_side(checks: &[Check]) -> Vec<Value> {
    let told = |check: &Check| {
        json!({
            "since": check.since.name(),
            "days": check.days,
            "off_by": check.off_by,
            "range": check.range,
        })
    };
    let of = |since: Since| {
        let held = checks.iter().filter(move |check| check.since == since);
        held.filter(|check| check.options.follow(check.way))
    };
    let pairs = of(Since::Furthest).zip(of(Since::FirstFast));
    let rows = pairs.map(|(furthest, first)| {
        json!({
            "after_a": furthest.way.name(),
            "options": furthest.options.name(),
            "minutes": furthest.minutes,
            "known_only_afterwards": told(furthest),
            "known_at_the_time": told(first),
        })
    });
    rows.collect()
}

fn left_over(days: &[AfterDay], redraws: usize) -> Vec<Value> {
    let mut rows = Vec::new();
    for way in Way::ALL {
        for since in Since::ALL {
            for minutes in LATER {
                let left = moves(days, way)
                    .filter_map(|(_, held)| later(held, since, minutes)?.left_over)
                    .map(|left| [left, 1.0]);
                let left: Vec<[f64; 2]> = left.collect();
                let seed = SEED ^ (1 << 8 | rows.len() as u64);
                rows.push(json!({
                    "after_a": way.name(),
                    "since": since.name(),
                    "minutes": minutes,
                    "days": left.len(),
                    "mean": over(&left, |_| 1.0),
                    "range": ranged(left.len(), redraws, seed, |count| over(&left, count)),
                }));
            }
        }
    }
    rows
}

pub fn after_json(days: &[AfterDay], limits: &Limits, redraws: usize) -> Value {
    let found = checks(days, limits, redraws);
    let of_each = |of: &dyn Fn(Way) -> Value| -> Map<String, Value> {
        let ways = Way::ALL.into_iter();
        ways.map(|way| (way.name().to_string(), of(way))).collect()
    };
    let rows = found.iter().map(|check| {
        json!({
            "after_a": check.way.name(),
            "options": check.options.name(),
            "since": check.since.name(),
            "known_at_the_time": check.since == Since::FirstFast,
            "minutes": check.minutes,
            "days": check.days,
            "off_by": check.off_by,
            "range": check.range,
            "needed": check.needed,
            "judges": check.judges,
            "outcome": check.outcome,
        })
    });
    let back = Way::ALL.into_iter().flat_map(|way| moves(days, way));
    let back = back.filter_map(|(day, held)| {
        let back = held.back?;
        Some(json!({
            "date": day.date.to_string(),
            "after_a": held.way.name(),
            "minutes": back.minutes,
            "left_over": back.left_over,
        }))
    });
    let mut missed = Missed::new();
    for day in days {
        add_missed(&mut missed, &day.missed);
    }
    let dates = || days.iter().map(|day| day.date);
    let named = |date: Option<Date>| date.map(|date| date.to_string());
    json!({
        "about": ABOUT,
        "days": days.len(),
        "first": named(dates().min()),
        "last": named(dates().max()),
        "redraws": redraws,
        "fast_days": of_each(&|way| json!({
            "read": moves(days, way).count(),
            "too_late": days.iter().filter(|day| day.too_late.contains(&way)).count(),
        })),
        "sides": of_each(&|way| json!(side_s(&found, way))),
        "side_by_side": side_by_side(&found),
        "checks": rows.collect::<Vec<Value>>(),
        "left_over": left_over(days, redraws),
        "came_back": back.collect::<Vec<Value>>(),
        "missed": missed,
    })
}

pub fn after_csv(days: &[AfterDay]) -> String {
    let mut text = String::from(
        "date,days_left,after_a,began,first_fast,furthest,moved,usual_days,volatility_gained,\
         came_back_after,left_over_then,since,minutes,index_moved,left_over",
    );
    for options in Options::ALL {
        let name = options.name();
        put(&mut text, format_args!(",{name},{name}_off,{name}_by"));
    }
    text.push('\n');
    for day in days {
        for held in &day.moves {
            for later in &held.later {
                line(&mut text, day, held, later);
            }
        }
    }
    text
}

fn line(text: &mut String, day: &AfterDay, held: &AfterMove, later: &Later) {
    let known = |value: Option<f64>| value.map(|value| format!("{value:.6}")).unwrap_or_default();
    let found = held.found;
    let [began, first_fast, furthest] =
        [found.began, found.first_fast, found.furthest].map(time_of);
    let (date, days_left, way) = (day.date, day.days_left, held.way.name());
    put(
        text,
        format_args!("{date},{days_left},{way},{began},{first_fast},{furthest}"),
    );
    let back = held.back.map(|back| back.minutes.to_string());
    for value in [
        format!("{:.6}", held.movement),
        known(held.usual_days),
        known(held.gained),
        back.unwrap_or_default(),
        known(held.back.and_then(|back| back.left_over)),
        later.since.name().to_string(),
        later.minutes.to_string(),
        format!("{:.6}", later.movement),
        known(later.left_over),
    ] {
        put(text, format_args!(",{value}"));
    }
    for options in Options::ALL {
        let sums = later.options.get(&options).cloned().unwrap_or_default();
        let off = sums
            .predicted
            .first()
            .map(|predicted| predicted - sums.real);
        let by = off.map(|_| measured_by(options, &sums));
        put(
            text,
            format_args!(",{},{},{}", sums.options, known(off), known(by)),
        );
    }
    text.push('\n');
}

fn put(text: &mut String, part: std::fmt::Arguments<'_>) {
    let written = text.write_fmt(part);
    debug_assert!(written.is_ok());
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/after_report.rs"]
mod tests;
