use crate::whatif::breaks::{LEAST_PATHS, SIDES, WholeDays, above_the_middle, as_often};
use crate::whatif::form::Way;
use crate::whatif::luck::Stands;
use serde_json::{Map, Value, json};
use time::Date;

const STANDS_AT: usize = 315;
const CLOSES_AT: usize = 375;
pub const KINDS: [&str; 3] = ["no_expiry", "weekly_expiry", "monthly_expiry"];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Hour {
    is_far: bool,
    way: Way,
    size: f64,
    goes_on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastHourSeen {
    pub date: Date,
    pub kind: usize,
    pub is_far: bool,
    pub way: Way,
    pub alike: usize,
    pub stands: Option<Stands>,
    pub goes_on: bool,
    pub paths_go_on: f64,
}

pub fn size(logs: &[f64]) -> f64 {
    let steps = logs.windows(2).map(|two| two[1] - two[0]);
    steps.map(|step| step * step).sum::<f64>().sqrt()
}

fn hour(logs: &[f64], usual: f64) -> Option<Hour> {
    let last = logs.get(STANDS_AT..=CLOSES_AT)?;
    let (stood, moved) = (last[0] - logs[0], last[CLOSES_AT - STANDS_AT] - last[0]);
    let size = size(last);
    (!size.is_nan()).then_some(Hour {
        is_far: stood.abs() >= usual,
        way: Way::of(0.0, stood),
        size,
        goes_on: stood * moved > 0.0,
    })
}

pub fn last_hour_seen(date: Date, days: &WholeDays, kind: usize) -> Option<LastHourSeen> {
    let real = hour(&days.real, days.usual)?;
    let paths = days.paths.iter().filter_map(|logs| hour(logs, days.usual));
    let alike = paths.filter(|path| (path.is_far, path.way) == (real.is_far, real.way));
    let alike: Vec<Hour> = alike.collect();
    let on = alike.iter().filter(|path| path.goes_on).count();
    let stands = || Stands::among(alike.iter().map(|path| path.size), real.size);
    Some(LastHourSeen {
        date,
        kind,
        is_far: real.is_far,
        way: real.way,
        alike: alike.len(),
        stands: (alike.len() >= LEAST_PATHS).then(stands),
        goes_on: real.goes_on,
        paths_go_on: on as f64 / alike.len() as f64,
    })
}

pub fn last_hour_json(seen: &[LastHourSeen], days: usize) -> Value {
    let kinds = KINDS.iter().enumerate().map(|(kind, name)| {
        let marks = [(true, "a_day_s_move_away"), (false, "nearer")];
        let marks = marks.into_iter().flat_map(|(is_far, stood)| {
            Way::ALL.iter().enumerate().flat_map(move |(side, way)| {
                let days = || {
                    let days = seen.iter().filter(move |day| day.stands.is_some());
                    days.filter(move |day| (day.kind, day.is_far, day.way) == (kind, is_far, *way))
                };
                let stands: Vec<Stands> = days().filter_map(|day| day.stands).collect();
                let on = days().map(|day| (day.goes_on, day.paths_go_on));
                let what = [
                    format!("{stood}: larger than on the middle path"),
                    format!("{stood}: goes on the same way"),
                ];
                [
                    above_the_middle(("last_hour", &what[0], SIDES[side]), &stands),
                    as_often(("last_hour", &what[1], SIDES[side]), on),
                ]
            })
        });
        let marks: Vec<Value> = marks.map(|mark| mark.json()).collect();
        (name.to_string(), json!(marks))
    });
    let mut told: Map<String, Value> = kinds.collect();
    let without = json!(days - seen.len());
    told.insert("days_without_a_whole_last_hour".to_string(), without);
    Value::Object(told)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/last_hour.rs"]
mod tests;
