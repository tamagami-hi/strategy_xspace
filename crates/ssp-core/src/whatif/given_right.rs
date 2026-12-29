use crate::sweep::seeded::SplitMix64;
use crate::whatif::given_seen::{HourHeld, LARGE_FROM, all_hold, marks_of};
use crate::whatif::luck::Stands;
use crate::whatif::redraw::SEED;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::Date;

const TRIES: usize = 2_000;

pub struct Hours<'a> {
    pub place: usize,
    pub days: Vec<(Date, &'a HourHeld)>,
}

struct Asked {
    day: usize,
    paths: usize,
    is_large: bool,
}

fn asked(places: &[Hours<'_>]) -> (usize, Vec<(usize, Vec<Asked>)>) {
    let mut days: BTreeMap<Date, usize> = BTreeMap::new();
    let each = places.iter().map(|hours| {
        let each = hours.days.iter().map(|(date, hour)| {
            let next = days.len();
            Asked {
                day: *days.entry(*date).or_insert(next),
                paths: hour.knowing.of,
                is_large: hour.usual_hours.abs() >= LARGE_FROM,
            }
        });
        (hours.place, each.collect())
    });
    let each = each.collect();
    (days.len(), each)
}

fn as_far_along(drawn: u64, paths: usize) -> usize {
    let places = paths as u128 + 1;
    ((u128::from(drawn) * places) >> u64::BITS) as usize
}

fn holds(place: usize, asked: &[Asked], mut drawn: impl FnMut(usize) -> u64) -> bool {
    let each = asked.iter().map(|asked| Stands {
        under: as_far_along(drawn(asked.day), asked.paths),
        alike: 0,
        of: asked.paths,
    });
    let every: Vec<Stands> = each.collect();
    let large = every.iter().zip(asked).filter(|(_, asked)| asked.is_large);
    let large: Vec<Stands> = large.map(|(stands, _)| *stands).collect();
    all_hold(&marks_of((place, false), &every)) && all_hold(&marks_of((place, true), &large))
}

pub fn a_right_tool_holds(places: &[Hours<'_>]) -> Value {
    if places.iter().any(|hours| hours.days.is_empty()) {
        return Value::Null;
    }
    let (days, asked) = asked(places);
    let mut dice = SplitMix64::new(SEED);
    let mut held = [0_usize; 2];
    for _ in 0..TRIES {
        let of_a_day: Vec<u64> = (0..days).map(|_| dice.next_u64()).collect();
        let mut each = asked.iter();
        held[0] +=
            usize::from(each.all(|(place, asked)| holds(*place, asked, |day| of_a_day[day])));
        let mut each = asked.iter();
        held[1] +=
            usize::from(each.all(|(place, asked)| holds(*place, asked, |_| dice.next_u64())));
    }
    let [alike, by_itself] = held.map(|held| held as f64 / TRIES as f64);
    json!({
        "if_a_day_stands_alike_for_all": alike,
        "if_each_stands_by_itself": by_itself,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/given_right.rs"]
mod tests;
