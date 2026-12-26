use crate::whatif::cut::{Cut, Point, height_and_tilt};
use crate::whatif::errors::{Dialled, NO_DIAL};
use crate::whatif::form::{After, Group, Key, Way};
use crate::whatif::judge::{FIRST_START, Judged, Missed};
use crate::whatif::report::time_of;
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::MINUTE;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use time::Date;

const HOUR_STEPS_EVERY: u64 = 300;
const NOT_READ: &str = "smile_outside_the_rule_s";
const SIDES: [Option<Way>; 3] = [None, Some(Way::Fall), Some(Way::Rise)];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub second: u64,
    pub after: After,
    pub group: Group,
    pub movement: f64,
    pub change: f64,
    pub height: f64,
    pub tilt: f64,
}

impl Step {
    fn way(&self) -> Way {
        Way::of(0.0, self.movement)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnDay {
    pub date: Date,
    pub days_left: usize,
    pub rule_year: i32,
    pub steps: Vec<Step>,
    pub missed: Missed,
}

pub fn own_day(day: &Judged, rule_year: i32, rule: &dyn Dialled) -> OwnDay {
    let (first, close) = (day.hours.open + FIRST_START, day.hours.close);
    let cuts: BTreeMap<u64, Result<Cut, &'static str>> = (first..=close)
        .step_by(MINUTE as usize)
        .map(|second| (second, day.cut(second)))
        .collect();
    let read = |second: u64, end: &str| match cuts.get(&second) {
        Some(Ok(cut)) => Ok(cut),
        Some(Err(reason)) => Err(format!("{end}_{reason}")),
        None => Err(format!("{end}_no_frame")),
    };
    let (mut steps, mut missed) = (Vec::new(), Missed::new());
    for (after, every) in [(After::Five, MINUTE), (After::Sixty, HOUR_STEPS_EVERY)] {
        for start in (first..close).step_by(every as usize) {
            let Some(end) = after.end(start, close) else {
                continue;
            };
            let found = read(start, "start").and_then(|then| {
                let now = read(end, "end")?;
                Ok(step(day, rule, (start, after, end), (then, now))?)
            });
            match found {
                Ok(step) => steps.push(step),
                Err(reason) => *missed.entry(reason).or_default() += 1,
            }
        }
    }
    OwnDay {
        date: day.day.date,
        days_left: day.day.days_left,
        rule_year,
        steps,
        missed,
    }
}

fn step(
    day: &Judged,
    rule: &dyn Dialled,
    (start, after, end): (u64, After, u64),
    (then, now): (&Cut, &Cut),
) -> Result<Step, &'static str> {
    let ahead = Ahead::new(then, now.moment);
    let key = Key {
        after,
        group: Group::of(&day.day, day.clock().settles(), start),
        way: Way::of(then.moment.index, now.moment.index),
    };
    let minutes = (end - start) as f64 / MINUTE as f64;
    let rule = rule.rule(key, minutes, day.vix, ahead.usual_days());
    let left = left_over(&ahead, now, rule.ok_or(NO_DIAL)?).ok_or(NOT_READ)?;
    Ok(Step {
        second: end,
        after,
        group: key.group,
        movement: ahead.movement(),
        change: (left.real / then.height).ln(),
        height: left.height,
        tilt: left.tilt,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LeftOver {
    pub(super) real: f64,
    pub(super) height: f64,
    pub(super) tilt: f64,
}

pub(super) fn left_over(ahead: &Ahead<'_>, now: &Cut, rule: Rule) -> Option<LeftOver> {
    let (mut real, mut predicted) = (Vec::new(), Vec::new());
    for point in &now.points {
        let sigma = ahead.sigma(ahead.strike_at(point.x), rule);
        if let Some(sigma) = sigma.filter(|sigma| *sigma > 0.0) {
            real.push(*point);
            predicted.push(Point { sigma, ..*point });
        }
    }
    let (height, tilt) = height_and_tilt(&real)?;
    let (ruled, leaned) = height_and_tilt(&predicted)?;
    Some(LeftOver {
        real: height,
        height: (height / ruled).ln(),
        tilt: tilt - leaned,
    })
}

pub fn own_json(days: &[OwnDay]) -> Value {
    let tested: Vec<&OwnDay> = days
        .iter()
        .filter(|day| day.rule_year == day.date.year())
        .collect();
    let mut rows = Vec::new();
    for after in [After::Five, After::Sixty] {
        for group in Group::ALL {
            for side in SIDES {
                rows.extend(own_row(&tested, (after, group), side));
            }
        }
    }
    Value::Array(rows)
}

fn own_row(days: &[&OwnDay], (after, group): (After, Group), side: Option<Way>) -> Option<Value> {
    let mut dates = BTreeSet::new();
    let mut steps = Vec::new();
    for day in days {
        for step in &day.steps {
            let asked = side.is_none_or(|side| step.way() == side);
            if asked && (step.after, step.group) == (after, group) {
                dates.insert(day.date);
                steps.push(*step);
            }
        }
    }
    if steps.is_empty() {
        return None;
    }
    let of = |part: fn(&Step) -> f64| {
        let pairs = steps.iter().map(|step| (step.movement, part(step)));
        Left::of(&pairs.collect::<Vec<(f64, f64)>>())
    };
    let (height, tilt) = (of(|step| step.height), of(|step| step.tilt));
    let squares = |part: fn(&Step) -> f64| {
        let squares = steps.iter().map(|step| part(step).powi(2));
        squares.sum::<f64>()
    };
    let changed = squares(|step| step.change);
    let left = squares(|step| step.height);
    Some(json!({
        "after": after.name(),
        "group": group.name(),
        "side": side.map_or("both", Way::name),
        "days": dates.len(),
        "steps": steps.len(),
        "explained": (changed > 0.0).then(|| 1.0 - left / changed),
        "height_mean": height.mean,
        "height_size": height.size,
        "height_link": height.link,
        "tilt_mean": tilt.mean,
        "tilt_size": tilt.size,
        "tilt_link": tilt.link,
    }))
}

struct Left {
    mean: f64,
    size: f64,
    link: Option<f64>,
}

impl Left {
    fn of(pairs: &[(f64, f64)]) -> Self {
        let count = pairs.len() as f64;
        let mean = |part: fn(&(f64, f64)) -> f64| pairs.iter().map(part).sum::<f64>() / count;
        let (mean_x, mean_y) = (mean(|pair| pair.0), mean(|pair| pair.1));
        let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
        for (x, y) in pairs {
            let (x, y) = (x - mean_x, y - mean_y);
            xx += x * x;
            yy += y * y;
            xy += x * y;
        }
        Self {
            mean: mean_y,
            size: (yy / count).sqrt(),
            link: (xx > 0.0 && yy > 0.0).then(|| xy / (xx * yy).sqrt()),
        }
    }
}

pub fn own_csv(days: &[OwnDay]) -> String {
    let mut text = String::from("date,minute,days_left,rule_year,index_move,own_height,own_tilt\n");
    for day in days {
        let fives = day.steps.iter().filter(|step| step.after == After::Five);
        for step in fives {
            let written = writeln!(
                text,
                "{},{},{},{},{:.8},{:.8},{:.8}",
                day.date,
                time_of(step.second),
                day.days_left,
                day.rule_year,
                step.movement,
                step.height.exp(),
                step.tilt,
            );
            debug_assert!(written.is_ok());
        }
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/own.rs"]
mod tests;
