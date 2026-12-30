use crate::whatif::by_week::ByWeek;
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::luck::Stands;
use crate::whatif::paths::today;
use crate::whatif::real_way::moves;
use crate::whatif::sharp::{Sharp, last_sharp};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const AFTER: [usize; 2] = [30, 60];
const FIRST: usize = 30;
const LAST: usize = 330;
const EVERY: usize = 15;
const FAST: usize = 15;
const SLOW: usize = 30;
const YOUNG: usize = 15;
const AFTER_THE_FIRST_MINUTE: usize = 2;
const PAISE: f64 = 100.0;
const A_SIDE: usize = 20;
const TOO_MANY: f64 = 0.12;
const MORE_THAN_SLOW: f64 = 0.9;
const THE_RULE: &str = "written down before the year it is for was read: after fast and young \
    moves 12 or more of 100 ends lie outside the middle nine tenths after 30 minutes, and in 90 of \
    100 redraws of whole weeks they are more than after slow and young ones. Every day counts once";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum After {
    FastAndYoung,
    SlowAndYoung,
    BetweenAndYoung,
    Old,
    NoneYet,
}

impl After {
    pub const ALL: [Self; 5] = [
        Self::FastAndYoung,
        Self::SlowAndYoung,
        Self::BetweenAndYoung,
        Self::Old,
        Self::NoneYet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::FastAndYoung => "fast_and_young",
            Self::SlowAndYoung => "slow_and_young",
            Self::BetweenAndYoung => "between_and_young",
            Self::Old => "older",
            Self::NoneYet => "no_sharp_move_yet",
        }
    }

    pub fn of(sharp: Option<Sharp>, now: usize) -> Self {
        let Some(sharp) = sharp else {
            return Self::NoneYet;
        };
        match (now - sharp.furthest, sharp.took()) {
            (since, _) if since > YOUNG => Self::Old,
            (_, took) if took <= FAST => Self::FastAndYoung,
            (_, took) if took > SLOW => Self::SlowAndYoung,
            _ => Self::BetweenAndYoung,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Inside,
    AsTheMoveWent,
    AgainstTheMove,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharpSeen {
    pub date: Date,
    pub after: After,
    pub ends: [Option<End>; AFTER.len()],
}

pub fn sharp_starts() -> Vec<usize> {
    (FIRST..=LAST).step_by(EVERY).collect()
}

pub fn sharp_seen<D>(start: &Start<'_, D>) -> Option<SharpSeen> {
    let (so_far, index) = (today(start.known), start.known.cut().moment.index);
    let last = *so_far.logs().last()?;
    let levels = so_far.logs().iter().skip(AFTER_THE_FIRST_MINUTE);
    let in_paise = |level: f64| (level * PAISE).round() / PAISE;
    let levels: Vec<f64> = levels
        .map(|log| in_paise(index * (log - last).exp()))
        .collect();
    let sharp = last_sharp(&levels);
    let way = sharp.map_or(Way::Rise, |sharp| sharp.way);
    let (real, paths) = (start.way.column(), start.paths);
    let ends = AFTER.map(|minutes| {
        let ahead = minutes < paths.minutes();
        let stands = ahead.then(|| {
            let drawn = moves(&paths.spots(), minutes);
            Stands::among(drawn.ranked.into_iter(), moves(&real, minutes).ranked[0])
        })?;
        Some(match (stands.is_below(A_SIDE), stands.is_above(A_SIDE)) {
            (false, false) => End::Inside,
            (below, _) if below == (way == Way::Fall) => End::AsTheMoveWent,
            _ => End::AgainstTheMove,
        })
    });
    Some(SharpSeen {
        date: start.known.date(),
        after: After::of(sharp, levels.len() - 1),
        ends,
    })
}

struct OfADay {
    date: Date,
    starts: f64,
    outside: [f64; 2],
}

fn by_day(seen: &[&SharpSeen], (after, end): (After, usize)) -> Vec<OfADay> {
    let mut days: BTreeMap<Date, OfADay> = BTreeMap::new();
    for one in seen.iter().filter(|one| one.after == after) {
        let Some(found) = one.ends[end] else {
            continue;
        };
        let day = days.entry(one.date).or_insert(OfADay {
            date: one.date,
            starts: 0.0,
            outside: [0.0; 2],
        });
        day.starts += 1.0;
        match found {
            End::Inside => {}
            End::AsTheMoveWent => day.outside[0] += 1.0,
            End::AgainstTheMove => day.outside[1] += 1.0,
        }
    }
    days.into_values().collect()
}

impl OfADay {
    fn share(&self) -> f64 {
        self.outside.iter().sum::<f64>() / self.starts
    }
}

fn mean(days: &[OfADay], of: impl Fn(&OfADay) -> f64) -> Option<f64> {
    (!days.is_empty()).then(|| days.iter().map(of).sum::<f64>() / days.len() as f64)
}

fn told(days: &[OfADay], after: After) -> Value {
    let starts: f64 = days.iter().map(|day| day.starts).sum();
    let outside: f64 = days.iter().flat_map(|day| day.outside).sum();
    let side = |side: usize| {
        let has_a_way = after != After::NoneYet;
        let days = if has_a_way { days } else { &[] };
        mean(days, |day| day.outside[side] / day.starts)
    };
    json!({
        "days": days.len(),
        "starts": starts,
        "outside": mean(days, OfADay::share),
        "outside_as_the_move_went": side(0),
        "outside_against_the_move": side(1),
        "outside_with_every_start_once": (starts > 0.0).then(|| outside / starts),
    })
}

fn more_than_slow(fast: &[OfADay], slow: &[OfADay]) -> Option<f64> {
    if fast.is_empty() || slow.is_empty() {
        return None;
    }
    let both = || fast.iter().chain(slow);
    let weeks = ByWeek::of(both().map(|day| day.date));
    let of = |is_fast: bool, value: &dyn Fn(&OfADay) -> f64| -> Vec<f64> {
        let each = both().enumerate();
        each.map(|(at, day)| {
            if (at < fast.len()) == is_fast {
                value(day)
            } else {
                0.0
            }
        })
        .collect()
    };
    let (share, one) = (|day: &OfADay| day.share(), |_: &OfADay| 1.0);
    let values = [
        of(true, &share),
        of(true, &one),
        of(false, &share),
        of(false, &one),
    ];
    let drawn = weeks.redrawn(values.each_ref().map(Vec::as_slice));
    let with_both = drawn
        .iter()
        .filter(|[_, fast, _, slow]| *fast > 0.0 && *slow > 0.0);
    let (mut above, mut count) = (0.0, 0.0);
    for [fast, fasts, slow, slows] in with_both {
        count += 1.0;
        above += f64::from(u8::from(fast / fasts > slow / slows));
    }
    (count > 0.0).then(|| above / count)
}

fn at_an_end(seen: &[&SharpSeen], end: usize) -> Value {
    let days = After::ALL.map(|after| by_day(seen, (after, end)));
    let mut json = Map::new();
    for (after, days) in After::ALL.iter().zip(&days) {
        json.insert(after.name().to_string(), told(days, *after));
    }
    let [fast, slow, ..] = &days;
    let more = more_than_slow(fast, slow);
    json.insert(
        "fast_above_slow_in_so_many_redraws".to_string(),
        json!(more),
    );
    if end == 0 {
        let outside = mean(fast, OfADay::share);
        let holds = outside.zip(more);
        let holds = holds.map(|(outside, more)| outside >= TOO_MANY && more >= MORE_THAN_SLOW);
        json.insert("a_number_may_be_proposed".to_string(), json!(holds));
    }
    Value::Object(json)
}

pub fn sharp_json(seen: &[SharpSeen]) -> Value {
    let ends = |seen: &[&SharpSeen]| {
        let ends = AFTER.iter().enumerate();
        let ends = ends.map(|(end, minutes)| (format!("{minutes}_minutes"), at_an_end(seen, end)));
        Value::Object(ends.collect())
    };
    let years: BTreeSet<i32> = seen.iter().map(|one| one.date.year()).collect();
    let by_year = years.into_iter().map(|year| {
        let of: Vec<&SharpSeen> = seen.iter().filter(|one| one.date.year() == year).collect();
        (year.to_string(), ends(&of))
    });
    json!({
        "judges": false,
        "the_rule": THE_RULE,
        "all_years": ends(&seen.iter().collect::<Vec<&SharpSeen>>()),
        "by_year": by_year.collect::<Map<String, Value>>(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/sharp_ends.rs"]
mod tests;
