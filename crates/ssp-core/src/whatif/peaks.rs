use crate::archive::chain::columns::Side;
use crate::whatif::cloud::Columns;
use crate::whatif::fast::FAST;
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::mark::{Mark, counts};
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::seen::AShare;
use crate::whatif::spot::{Hours, MINUTE};
use serde_json::{Value, json};
use time::Date;

const HOUR: usize = 60;
const FIRST: usize = 30;
const LEAVES: usize = 15;
const ON_EXPIRY_DAY_BEFORE: usize = 345;
const BACK_BY: f64 = 1.0 / 3.0;
const OUT: [(&str, f64); 2] = [("near", 0.005), ("far", 0.02)];
const RIGHT_IN: f64 = 0.98;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackAgain {
    pub share: f64,
    pub half_by: Option<usize>,
}

pub fn back_again(prices: &Columns<'_>, peak: f64) -> BackAgain {
    let mut waits: Vec<usize> = (0..prices.paths()).collect();
    let mut came: Vec<usize> = Vec::new();
    for minute in 1..prices.minutes() {
        let now = prices.at(minute);
        waits.retain(|path| {
            let again = f64::from(now[*path]) >= peak;
            if again {
                came.push(minute);
            }
            !again
        });
    }
    BackAgain {
        share: came.len() as f64 / prices.paths() as f64,
        half_by: came.get(came.len().saturating_sub(1) / 2).copied(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GivenBack {
    pub way: Way,
    pub began: usize,
    pub furthest: usize,
    pub start: usize,
}

fn began(closes: &[Option<f64>], at: usize, way: Way) -> Option<usize> {
    let now = closes[at]?;
    let before = closes[..at].iter().enumerate().rev().take(HOUR);
    let before = before.filter_map(|(at, close)| Some((at, (*close)?)));
    let from = before.reduce(|best, one| match way.gone(one.1, best.1) > 0.0 {
        true => one,
        false => best,
    })?;
    (way.gone(from.1, now) >= FAST).then_some(from.0)
}

fn of_way(closes: &[Option<f64>], way: Way, last: usize) -> Option<GivenBack> {
    let mut held: Option<(usize, usize)> = None;
    for start in 1..=last.min(closes.len().saturating_sub(1)) {
        let Some(now) = closes[start] else {
            continue;
        };
        let Some((from, furthest)) = held else {
            held = began(closes, start, way).map(|from| (from, start));
            continue;
        };
        let (then, extreme) = (closes[from]?, closes[furthest]?);
        if way.gone(extreme, now) > 0.0 {
            held = Some((from, start));
        } else if start >= FIRST && (now - extreme) / (then - extreme) >= BACK_BY {
            return Some(GivenBack {
                way,
                began: from,
                furthest,
                start,
            });
        }
    }
    None
}

pub fn given_back(closes: &[Option<f64>], days_left: usize) -> Option<GivenBack> {
    let last = closes.len().saturating_sub(1 + LEAVES);
    let last = match days_left {
        0 => last.min(ON_EXPIRY_DAY_BEFORE - 1),
        _ => last,
    };
    let each = Way::ALL.into_iter();
    each.filter_map(|way| of_way(closes, way, last))
        .min_by_key(|found| found.start)
}

pub fn closes_of(day: &impl PlayedDay, hours: Hours) -> Vec<Option<f64>> {
    let ends = (hours.open + MINUTE..=hours.close).step_by(MINUTE as usize);
    std::iter::once(day.opened(hours.open))
        .chain(ends.map(|ends| day.closes(ends).index))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asked {
    pub side: Side,
    pub out: usize,
    pub peak: f64,
    pub again: AShare,
    pub half_by: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeaksSeen {
    pub date: Date,
    pub found: GivenBack,
    pub asked: Vec<Asked>,
}

fn strike(start_index: f64, side: Side, out: f64, strikes: &[f64]) -> Option<f64> {
    let wanted = match side {
        Side::Put => start_index * (1.0 - out),
        Side::Call => start_index * (1.0 + out),
    };
    let each = strikes.iter().copied();
    each.min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs()))
}

pub fn peaks_seen<D: PlayedDay>(
    start: &Start<'_, D>,
    found: GivenBack,
) -> Result<PeaksSeen, NotKnown> {
    let hours = start.known.hours();
    let second = |minute: usize| hours.open + minute as u64 * MINUTE;
    let index = start.day.closes(second(found.furthest)).index;
    let index = index.ok_or(NotKnown::NoIndex)?;
    let pricer = Pricer::new(start.known, start.behind, start.paths, start.dialled)?;
    let last = start.behind.close();
    let mut asked = Vec::new();
    for side in [Side::Put, Side::Call] {
        for (out, (_, away)) in OUT.iter().enumerate() {
            let strike = strike(index, side, *away, &start.known.prices().strikes);
            let Some(strike) = strike else {
                continue;
            };
            let price = |minute: usize| {
                let traded = start.day.traded(hours.open, second(minute))?;
                traded.price(side, strike)
            };
            let so_far = (found.began.max(1)..=found.start).filter_map(price);
            let Some(peak) = so_far.reduce(f64::max) else {
                continue;
            };
            let priced = pricer.contract(Contract { side, strike });
            let paths = back_again(&priced.columns(), peak);
            let real = (found.start + 1..=last).filter_map(price);
            asked.push(Asked {
                side,
                out,
                peak,
                again: AShare {
                    real: real.reduce(f64::max).is_some_and(|most| most >= peak),
                    paths: paths.share,
                },
                half_by: paths.half_by,
            });
        }
    }
    Ok(PeaksSeen {
        date: start.known.date(),
        found,
        asked,
    })
}

fn follows(side: Side, way: Way) -> bool {
    (side == Side::Put) == (way == Way::Fall)
}

pub fn peak_marks(seen: &[PeaksSeen]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (way, after) in Way::ALL.into_iter().zip(["after_a_fall", "after_a_rise"]) {
        for (side, name) in [(Side::Put, "puts"), (Side::Call, "calls")] {
            for (out, (far, _)) in OUT.iter().enumerate() {
                let days = seen.iter().filter(|day| day.found.way == way);
                let asked = days.flat_map(|day| &day.asked);
                let asked = asked.filter(|asked| asked.side == side && asked.out == out);
                let asked: Vec<AShare> = asked.map(|asked| asked.again).collect();
                let shares: Vec<f64> = asked.iter().map(|one| one.paths).collect();
                let count = asked.iter().filter(|one| one.real).count() as f64;
                let what = format!("{far} {name} whose peak came back");
                let found = (count, counts(&shares, RIGHT_IN));
                let mark = Mark::of(("peak", &what, after), asked.len(), found);
                marks.push(mark.with((!follows(side, way)).then_some("shown")));
            }
        }
    }
    marks
}

fn by_thirds(seen: &[PeaksSeen]) -> Vec<Value> {
    let each = seen.iter().flat_map(|day| {
        let asked = day.asked.iter();
        asked.filter(|asked| follows(asked.side, day.found.way))
    });
    let mut each: Vec<AShare> = each.map(|asked| asked.again).collect();
    each.sort_by(|a, b| a.paths.total_cmp(&b.paths));
    let third = each.len().div_ceil(3).max(1);
    let groups = each.chunks(third).map(|group| {
        let count = group.len() as f64;
        json!({
            "asked": group.len(),
            "the_paths_say": group.iter().map(|one| one.paths).sum::<f64>() / count,
            "came_back": group.iter().filter(|one| one.real).count() as f64 / count,
        })
    });
    groups.collect()
}

pub fn peaks_json(seen: &[PeaksSeen]) -> Value {
    let marks = peak_marks(seen);
    let mut judging = marks.iter().filter(|mark| mark.word.is_none());
    let passes = !seen.is_empty() && judging.all(|mark| mark.passes && mark.days > 0);
    json!({
        "days": seen.len(),
        "passes": passes,
        "marks": marks.iter().map(Mark::json).collect::<Vec<Value>>(),
        "by_what_the_paths_said": by_thirds(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/peaks.rs"]
mod tests;
