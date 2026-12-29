use crate::whatif::early::{EarlySeen, STARTS, Weight};
use crate::whatif::force::{Force, Held};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const JUDGED_FROM: i32 = 2020;
const POOLED: usize = 3;
const EARLY: usize = 5;
const WORSE_AT_MOST: f64 = 1.005;
const OPENS: usize = 9 * 60 + 15;
const HOUR: usize = 60;
const CHOSEN: &str = "chosen";

#[derive(Debug, Clone, Copy)]
struct Day<'a>(&'a [EarlySeen]);

impl Day<'_> {
    fn year(&self) -> i32 {
        self.0[0].date.year()
    }

    fn missed(&self, start: usize, weight: Weight) -> f64 {
        let seen = &self.0[start];
        seen.miss(weight.share(seen.at))
    }

    fn miss(&self, weight: Weight) -> f64 {
        let each = (0..POOLED).map(|start| self.missed(start, weight).abs());
        each.sum::<f64>() / POOLED as f64
    }
}

type Judged<'a> = (Day<'a>, Weight);

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = values.len() as f64;
    values.sum::<f64>() / count
}

fn least_before(days: &[Day<'_>], year: i32) -> Option<Weight> {
    let before = &days[..days.partition_point(|day| day.year() < year)];
    let total = |weight: Weight| before.iter().map(|day| day.miss(weight)).sum::<f64>();
    let tried = Weight::ASKED.map(|weight| (weight, total(weight)));
    let least = tried.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    (!before.is_empty()).then_some(least.0)
}

fn told(of: impl Fn(Option<Weight>) -> f64) -> Value {
    let each = Weight::ASKED.map(|weight| (weight.name(), json!(of(Some(weight)))));
    let chosen = (CHOSEN.to_string(), json!(of(None)));
    Value::Object(each.into_iter().chain([chosen]).collect())
}

fn named(at: usize) -> String {
    let minute = OPENS + at;
    format!("{:02}:{:02}", minute / HOUR, minute % HOUR)
}

fn year(judged: &[Judged<'_>]) -> Value {
    let miss = |weight: Option<Weight>| {
        let each = judged.iter();
        mean(each.map(|(day, chosen)| day.miss(weight.unwrap_or(*chosen))))
    };
    json!({
        "year": judged[0].0.year(),
        "days": judged.len(),
        "chosen": judged[0].1.name(),
        "miss": told(miss),
    })
}

fn start_miss(judged: &[Judged<'_>], start: usize, weight: Option<Weight>) -> f64 {
    let each = judged.iter();
    mean(each.map(|(day, chosen)| day.missed(start, weight.unwrap_or(*chosen)).abs()))
}

fn start(judged: &[Judged<'_>], start: usize) -> Value {
    let at = STARTS[start];
    let leans = |weight: Option<Weight>| {
        let each = judged.iter();
        mean(each.map(|(day, chosen)| day.missed(start, weight.unwrap_or(*chosen))))
    };
    let shares = Weight::ASKED.map(|weight| (weight.name(), json!(weight.share(at))));
    json!({
        "start": named(at),
        "shares": Value::Object(shares.into_iter().collect()),
        "miss": told(|weight| start_miss(judged, start, weight)),
        "leans": told(leans),
    })
}

pub fn early_json(seen: &[EarlySeen]) -> Option<Map<String, Value>> {
    let (whole, not_whole): (Vec<_>, Vec<_>) = seen
        .chunk_by(|a, b| a.date == b.date)
        .partition(|day| day.len() == STARTS.len());
    let days: Vec<Day<'_>> = whole.into_iter().map(Day).collect();
    let mut chosen: BTreeMap<i32, Option<Weight>> = BTreeMap::new();
    let judged = days.iter().filter(|day| day.year() >= JUDGED_FROM);
    let judged = judged.filter_map(|day| {
        let year = day.year();
        let weight = chosen
            .entry(year)
            .or_insert_with(|| least_before(&days, year));
        Some((*day, (*weight)?))
    });
    let judged: Vec<Judged<'_>> = judged.collect();
    let years: Vec<&[Judged<'_>]> = judged.chunk_by(|a, b| a.0.year() == b.0.year()).collect();
    let new: Vec<f64> = judged
        .iter()
        .map(|(day, weight)| day.miss(*weight))
        .collect();
    let as_it_is: Vec<f64> = judged
        .iter()
        .map(|(day, _)| day.miss(Weight::AsItIs))
        .collect();
    let held = |misses| Held {
        misses,
        marks: &[],
        edges_hold: true,
    };
    let force = Force::of(&held(&new), &held(&as_it_is))?;
    let less = years.iter().filter(|year| {
        let of = |weight: fn(&Judged<'_>) -> f64| year.iter().map(weight).sum::<f64>();
        of(|(day, chosen)| day.miss(*chosen)) < of(|(day, _)| day.miss(Weight::AsItIs))
    });
    let less = less.count();
    let is_worse = |start: usize| {
        let [new, old] = [None, Some(Weight::AsItIs)].map(|of| start_miss(&judged, start, of));
        new > WORSE_AT_MOST * old
    };
    let worse: Vec<String> = (0..EARLY)
        .filter(|start| is_worse(*start))
        .map(|start| named(STARTS[start]))
        .collect();
    let passes = force.passes && 2 * less > years.len() && worse.is_empty();
    let starts: Vec<Value> = (0..STARTS.len()).map(|at| start(&judged, at)).collect();
    let pooled: Vec<String> = STARTS[..POOLED].iter().map(|at| named(*at)).collect();
    let years: Vec<Value> = years.into_iter().map(year).collect();
    let found = json!({
        "passes": passes,
        "judged_together_at": pooled,
        "judged_days": judged.len(),
        "days_without_every_start": not_whole.len(),
        "chosen_beside_as_it_is": force.json(),
        "years_judged": years.len(),
        "years_with_a_smaller_miss": less,
        "worse_by_more_than_0_5_in_100_at": worse,
        "years": years,
        "starts": starts,
    });
    match found {
        Value::Object(found) => Some(found),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/early_report.rs"]
mod tests;
