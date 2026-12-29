use crate::whatif::fades::{BEND, TILT};
use crate::whatif::judging::Start;
use crate::whatif::mark::FIVE_IN_100;
use crate::whatif::paths::{Paths, Swap, swapped};
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_later::GROUPS;
use crate::whatif::priced_seen::{
    ENDS, MOST_DAYS_LEFT, PRICED, PricedSeen, Ticks, WENT, priced_on,
};
use crate::whatif::swap::went;
use serde_json::{Map, Value, json};

pub const READINGS: [&str; 6] = [
    "as_judged",
    "the_index_as_it_went",
    "the_height_as_the_rule_says",
    "the_tilt_as_at_the_start",
    "the_bend_as_at_the_start",
    "volatility_as_the_rule_says",
];
const A_HALF: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct WidthSeen {
    pub days_left: usize,
    pub went: [Option<f64>; ENDS.len()],
    pub readings: [PricedSeen; READINGS.len()],
}

pub fn width_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<WidthSeen> {
    let days_left = start.known.day().days_left;
    if days_left <= MOST_DAYS_LEFT {
        return None;
    }
    let real = start.way.column().path(0);
    let around = (start.known, start.behind, start.dialled);
    let index = Swap {
        index: Some(&real[..]),
        ..Swap::default()
    };
    let by_the_rule = Swap {
        by_the_rule: true,
        ..Swap::default()
    };
    let swapped = |swap| swapped(around, start.paths, swap).ok();
    let ruled = swapped(by_the_rule)?;
    let priced = |paths: &Paths| priced_on(start, paths).ok();
    Some(WidthSeen {
        days_left,
        went: went(&real),
        readings: [
            priced(start.paths)?,
            priced(&swapped(index)?)?,
            priced(&start.paths.with_the_height_of(&ruled))?,
            priced(&start.paths.without_the(TILT))?,
            priced(&start.paths.without_the(BEND))?,
            priced(&ruled)?,
        ],
    })
}

fn told(days: &[&WidthSeen], (of, end): (usize, usize)) -> Value {
    let each = READINGS.iter().enumerate().map(|(reading, name)| {
        let seen = days.iter().filter_map(|day| {
            let priced = &day.readings[reading];
            let ticks = priced.ticks[of][end]?;
            let is_known = ticks.middle.is_finite() && ticks.apart.is_finite();
            Some((priced.stands[of][end].filter(|_| is_known)?, ticks))
        });
        let seen: Vec<_> = seen.collect();
        let sum = |from: fn(Ticks) -> f64| seen.iter().map(|(_, ticks)| from(*ticks)).sum::<f64>();
        let (real, paths) = (
            sum(|ticks| ticks.rupees_over().abs()),
            sum(Ticks::rupees_apart),
        );
        let count = |tail| {
            let within = seen.iter().filter(|(stands, _)| stands.is_within(tail));
            within.count()
        };
        let days = seen.len() as f64;
        let told = json!({
            "days": seen.len(),
            "the_real_one_from_the_middle_in_rupees": real / days,
            "a_path_from_the_middle_in_rupees": paths / days,
            "the_real_one_over_a_path": real / paths,
            "within_90": count(FIVE_IN_100),
            "within_the_half": count(A_HALF),
        });
        (name.to_string(), told)
    });
    Value::Object(each.collect())
}

pub fn width_json(seen: &[WidthSeen]) -> Value {
    let groups = GROUPS.map(|(group, [least, most])| {
        let ways = [None, Some(0), Some(1)].map(|way: Option<usize>| {
            let priced = PRICED.iter().enumerate().map(|(of, name)| {
                let ends = ENDS.iter().enumerate().map(|(end, (at, _))| {
                    let is_its = |day: &&WidthSeen| {
                        let went = |way: usize| {
                            let moved = day.went[end].unwrap_or(0.0);
                            [moved < 0.0, moved > 0.0][way]
                        };
                        (least..=most).contains(&day.days_left) && way.is_none_or(went)
                    };
                    let days: Vec<&WidthSeen> = seen.iter().filter(is_its).collect();
                    (at.to_string(), told(&days, (of, end)))
                });
                (name.to_string(), Value::Object(ends.collect()))
            });
            let name = way.map_or("all", |way| WENT[way]);
            (name.to_string(), Value::Object(priced.collect()))
        });
        let ways: Map<String, Value> = ways.into_iter().collect();
        (group.to_string(), Value::Object(ways))
    });
    Value::Object(groups.into_iter().collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/width.rs"]
mod tests;
