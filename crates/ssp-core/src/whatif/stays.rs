use crate::sweep::seeded::SplitMix64;
use crate::whatif::behind::Behind;
use crate::whatif::by_week::ByWeek;
use crate::whatif::cloud::Columns;
use crate::whatif::judging::{DECIDES, Start};
use crate::whatif::paths::today;
use crate::whatif::ranked::{FIRST, SCORED_FROM};
use crate::whatif::seen::usual_move;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::f64::consts::TAU;
use time::Date;

pub const STAYS_FROM: [usize; 6] = [5, DECIDES, 75, 150, 225, 285];
const A_QUARTER: f64 = 0.25;
const NEEDED: f64 = 0.98;
const PERCENT: f64 = 100.0;
const LEFT_OUT: u32 = 11;
const PARTS: f64 = (1_u64 << 53) as f64;
const BELL: u64 = 0x5E34_0085;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closest {
    pub path: usize,
    pub average: f64,
    pub largest: f64,
    pub holds_the_high: bool,
    pub holds_the_low: bool,
    pub among_the_ten: f64,
    pub stayed_from: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaysSeen {
    pub date: Date,
    pub start: usize,
    pub usual: f64,
    pub ours: Closest,
    pub bell: Closest,
    pub past_days: usize,
    pub bell_of_as_many_days: Closest,
}

pub fn average_gaps(paths: &Columns<'_>, index: &Columns<'_>, minutes: (usize, usize)) -> Vec<f64> {
    let (from, until) = minutes;
    let mut away = vec![0.0; paths.paths()];
    for minute in from..=until {
        add(&mut away, paths.at(minute), index.at(minute)[0]);
    }
    let count = (until + 1 - from) as f64;
    away.into_iter().map(|away| away / count).collect()
}

fn add(away: &mut [f64], levels: &[f32], real: f32) {
    for (away, level) in away.iter_mut().zip(levels) {
        *away += f64::from((level - real).abs());
    }
}

fn unknown_last(gap: f64) -> f64 {
    if gap.is_nan() { f64::INFINITY } else { gap }
}

pub fn closest(paths: &Columns<'_>, index: &Columns<'_>, (until, usual): (usize, f64)) -> Closest {
    let average = average_gaps(paths, index, (1, until));
    let places = average.iter().copied().map(unknown_last).enumerate();
    let nearest = places.min_by(|a, b| a.1.total_cmp(&b.1));
    let path = nearest.map(|(path, _)| path).unwrap_or_default();
    let own = |minute: usize| f64::from(paths.at(minute)[path]);
    let real = |minute: usize| f64::from(index.at(minute)[0]);
    let far = |of: &dyn Fn(usize) -> f64, sign: f64| {
        let each = (0..=until).map(|minute| sign * of(minute));
        each.fold(f64::NEG_INFINITY, f64::max)
    };
    let holds = |sign: f64| (far(&own, sign) - far(&real, sign)).abs() <= A_QUARTER * usual;
    let (mut away, mut among, mut stayed_from) = (vec![0.0; paths.paths()], 0_usize, None);
    for minute in 1..=until {
        add(&mut away, paths.at(minute), index.at(minute)[0]);
        if minute < SCORED_FROM {
            continue;
        }
        let nearer = away.iter().filter(|other| **other < away[path]).count();
        let is_among = nearer < FIRST;
        among += usize::from(is_among);
        stayed_from = is_among.then(|| stayed_from.unwrap_or(minute));
    }
    let largest = (0..=until).map(|minute| (own(minute) - real(minute)).abs());
    Closest {
        path,
        average: average[path] / usual,
        largest: largest.fold(0.0, f64::max) / usual,
        holds_the_high: holds(1.0),
        holds_the_low: holds(-1.0),
        among_the_ten: among as f64 / (until + 1).saturating_sub(SCORED_FROM).max(1) as f64,
        stayed_from,
    }
}

fn bell(dice: &mut SplitMix64) -> f64 {
    let mut share = || ((dice.next_u64() >> LEFT_OUT) as f64 + 0.5) / PARTS;
    let (far, turn) = (share(), share());
    (-2.0 * far.ln()).sqrt() * (TAU * turn).cos()
}

pub fn bell_paths(
    behind: &Behind,
    (index, size): (f64, f64),
    (from, minutes, count): (usize, usize, usize),
    seed: u64,
) -> Vec<f32> {
    let mut dice = SplitMix64::new(seed ^ BELL);
    let mut stands = vec![0.0; count];
    let mut levels = vec![index as f32; count];
    for minute in from..from + minutes {
        let step = behind.usual(size, (minute, minute + 1));
        for stands in &mut stands {
            *stands += step * bell(&mut dice) - step * step / 2.0;
            levels.push((index * f64::exp(*stands)) as f32);
        }
    }
    levels
}

pub fn stays_seen<D>(start: &Start<'_, D>) -> Option<StaysSeen> {
    let (known, behind, from) = (start.known, start.behind, start.paths.from);
    let vix = known.india_vix()? / PERCENT;
    let (index, real) = (known.moment().index, start.way.column());
    let until = start.way.ended.unwrap_or(real.minutes() - 1);
    if until < SCORED_FROM {
        return None;
    }
    let usual = usual_move(vix, until) * index;
    let size = behind.size(today(known).logs(), from, vix);
    let seed = u64::from(known.date().to_julian_day().unsigned_abs()) << 9 | from as u64;
    let bell = |count: usize| {
        let bells = bell_paths(behind, (index, size), (from, until, count), seed);
        closest(&Columns::of(count, &bells), &real, (until, usual))
    };
    let first = start.paths.runs.first();
    let days: BTreeSet<u32> = first
        .into_iter()
        .flat_map(|run| run.taken.clone())
        .collect();
    Some(StaysSeen {
        date: known.date(),
        start: from,
        usual,
        ours: closest(&start.paths.spots(), &real, (until, usual)),
        bell: bell(start.paths.count),
        past_days: days.len(),
        bell_of_as_many_days: bell(days.len()),
    })
}

fn told(days: &[&StaysSeen], of: impl Fn(&StaysSeen) -> Closest) -> Value {
    let count = days.len().max(1) as f64;
    let mean =
        |each: &dyn Fn(&StaysSeen) -> f64| days.iter().map(|day| each(day)).sum::<f64>() / count;
    let share = |holds: &dyn Fn(Closest) -> bool| mean(&|day| f64::from(u8::from(holds(of(day)))));
    let mut from: Vec<usize> = days.iter().filter_map(|day| of(day).stayed_from).collect();
    from.sort_unstable();
    json!({
        "average_in_usual_moves": mean(&|day| of(day).average),
        "average_in_points": mean(&|day| of(day).average * day.usual),
        "largest_in_usual_moves": mean(&|day| of(day).largest),
        "largest_in_points": mean(&|day| of(day).largest * day.usual),
        "holds_the_high": share(&|closest| closest.holds_the_high),
        "holds_the_low": share(&|closest| closest.holds_the_low),
        "minutes_among_the_ten": mean(&|day| of(day).among_the_ten),
        "middle_day_stays_among_them_after_minutes": from.get(from.len() / 2),
        "days_that_end_among_them": from.len(),
    })
}

pub fn stays_json(seen: &[StaysSeen]) -> Value {
    let mut starts = Map::new();
    let mut passes = false;
    for start in STAYS_FROM {
        let days: Vec<&StaysSeen> = seen.iter().filter(|day| day.start == start).collect();
        let weeks = ByWeek::of(days.iter().map(|day| day.date));
        let nearer = |bell: fn(&StaysSeen) -> Closest| {
            let nearer = days.iter().map(|day| bell(day).average - day.ours.average);
            weeks.share_above_nothing(&nearer.collect::<Vec<f64>>())
        };
        let share = nearer(|day| day.bell);
        let past_days: usize = days.iter().map(|day| day.past_days).sum();
        if start == DECIDES {
            passes = share.is_some_and(|share| share >= NEEDED);
        }
        let minute = 9 * 60 + 15 + start;
        let named = format!("{:02}:{:02}", minute / 60, minute % 60);
        let found = json!({
            "days": days.len(),
            "judges": start == DECIDES,
            "nearer_than_the_bell_s_in": share,
            "the_closest": told(&days, |day| day.ours),
            "the_closest_of_a_bell": told(&days, |day| day.bell),
            "different_past_days": past_days as f64 / days.len().max(1) as f64,
            "of_a_bell_with_one_path_a_past_day": {
                "judges": false,
                "nearer_than_the_bell_s_in": nearer(|day| day.bell_of_as_many_days),
                "the_closest": told(&days, |day| day.bell_of_as_many_days),
            },
        });
        starts.insert(named, found);
    }
    json!({"passes": passes, "starts": starts})
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/stays.rs"]
mod tests;
