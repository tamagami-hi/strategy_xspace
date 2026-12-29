use crate::whatif::behind::Behind;
use crate::whatif::by_kind::Kind;
use crate::whatif::fast::FAST;
use crate::whatif::hours_after::HoursAfter;
use crate::whatif::judging::Start;
use crate::whatif::known::Known;
use crate::whatif::luck::{Stands, bell_miss, miss};
use crate::whatif::mark::EDGE;
use crate::whatif::paths::{Paths, RunDrawn};
use crate::whatif::real_way::{Moves, RealWay, moves};
use crate::whatif::turns::{Turns, turns_until};
use crate::whatif::ways::{WHOLE, logs, whole};
use time::Date;

pub const ENDS: [(&str, Option<usize>); 3] = [
    ("15_minutes", Some(15)),
    ("60_minutes", Some(60)),
    ("close", None),
];
pub const RIVALS: [&str; 4] = [
    "a_bell_at_india_vix",
    "past_days_unscaled",
    "a_bell_at_our_size",
    "no_move_at_all",
];
const PERCENT: f64 = 100.0;
const TRADING_DAYS: f64 = 250.0;
const A_DAY: f64 = 375.0;
const FIVE: usize = 5;
const HALF_HOUR: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtTheEnd {
    pub minutes: usize,
    pub stands: Stands,
    pub usual: f64,
    pub real: f64,
    pub miss: f64,
    pub rivals: [f64; RIVALS.len()],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfHour {
    pub of_the_day: usize,
    pub real: f64,
    pub paths: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AShare {
    pub real: bool,
    pub paths: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub date: Date,
    pub start: usize,
    pub days_left: usize,
    pub vix: f64,
    pub third: Option<usize>,
    pub ended: Option<usize>,
    pub paths_ended: usize,
    pub past_days: Option<[usize; 2]>,
    pub fewest_days: f64,
    pub fewest_smile_days: f64,
    pub kind: Option<Kind>,
    pub ends: [Option<AtTheEnd>; ENDS.len()],
    pub whole: [Stands; WHOLE.len()],
    pub half_hours: Vec<HalfHour>,
    pub fast_and_outside: AShare,
    pub turned: Option<AShare>,
    pub real_after: HoursAfter,
    pub paths_after: HoursAfter,
}

pub fn usual_move(vix: f64, minutes: usize) -> f64 {
    vix / TRADING_DAYS.sqrt() * (minutes as f64 / A_DAY).sqrt()
}

struct From<'a> {
    behind: &'a Behind,
    vix: f64,
    start: usize,
    so_far: &'a [f64],
}

impl From<'_> {
    fn end(&self, minutes: usize, real: &Moves, paths: Moves) -> AtTheEnd {
        let usual = usual_move(self.vix, minutes);
        let (to, moved) = (self.start + minutes, real.moved[0]);
        let alike = self.behind.alike().iter().map(|day| self.behind.walk(day));
        let alike = alike.filter(|walk| walk.holds(self.start, to));
        let mut then: Vec<f64> = alike
            .map(|walk| walk.logs()[to] - walk.logs()[self.start])
            .collect();
        let size = self.behind.size(self.so_far, self.start, self.vix);
        let own = self.behind.usual(size, (self.start, to));
        let mut values = paths.moved;
        AtTheEnd {
            minutes,
            stands: Stands::among(paths.ranked.into_iter(), real.ranked[0]),
            usual,
            real: moved,
            miss: miss(&mut values, moved) / usual,
            rivals: [
                bell_miss(usual, moved) / usual,
                miss(&mut then, moved) / usual,
                bell_miss(own, moved) / usual,
                moved.abs() / usual,
            ],
        }
    }
}

fn half_hours(start: usize, vix: f64, real: &[f64], paths: &[Vec<f64>]) -> Vec<HalfHour> {
    let first = start.next_multiple_of(FIVE);
    let moved = |logs: &[f64], at: usize| {
        let (from, to) = (at - start, at - start + FIVE);
        Some((logs.get(to)? - logs.get(from)?).abs() / vix)
    };
    let mut found: Vec<HalfHour> = Vec::new();
    for at in (first..start + real.len().saturating_sub(FIVE)).step_by(FIVE) {
        let Some(came) = moved(real, at) else {
            continue;
        };
        let drawn = paths.iter().filter_map(|logs| moved(logs, at));
        let (sum, count) = drawn.fold((0.0, 0.0), |(sum, count), moved| (sum + moved, count + 1.0));
        let of_the_day = at / HALF_HOUR;
        if found
            .last()
            .is_none_or(|last| last.of_the_day != of_the_day)
        {
            found.push(HalfHour {
                of_the_day,
                real: 0.0,
                paths: 0.0,
            });
        }
        if let Some(last) = found.last_mut().filter(|_| count > 0.0) {
            last.real += came;
            last.paths += sum / count;
        }
    }
    found
}

pub fn seen(known: &Known, behind: &Behind, paths: &Paths, way: &RealWay) -> Option<Seen> {
    let (start, vix) = (paths.from, known.india_vix()? / PERCENT);
    let (real, spots) = (way.column(), paths.spots());
    let so_far = crate::whatif::paths::today(known);
    let last = spots.minutes() - 1;
    let from = From {
        behind,
        vix,
        start,
        so_far: so_far.logs(),
    };
    let ends = ENDS.map(|(_, minutes)| {
        let minutes = match minutes {
            None => last,
            Some(minutes) if minutes < last => minutes,
            Some(_) => return None,
        };
        let (real, paths) = (moves(&real, minutes), moves(&spots, minutes));
        Some(from.end(minutes, &real, paths))
    });
    let real_logs = logs(&real, 0);
    let path_logs: Vec<Vec<f64>> = (0..paths.count).map(|path| logs(&spots, path)).collect();
    let each: Vec<[f64; WHOLE.len()]> = path_logs.iter().map(|logs| whole(logs)).collect();
    let came = whole(&real_logs);
    let closes = moves(&spots, last);
    let fast = |whole: &[f64; WHOLE.len()]| whole[0].max(whole[1]) >= FAST;

    let edges = edges_of(&closes.ranked);
    let fast_paths = each.iter().zip(&closes.ranked);
    let fast_paths =
        fast_paths.filter(|(whole, close)| fast(whole) && edges.is_one_of_the_outer(**close));
    let turned = turns_until(known, behind, start)
        .ok()
        .filter(|(until, _)| *until > start)
        .map(|(until, usual)| {
            let count = |logs: &Vec<f64>| {
                let mut turns = Turns::default();
                turns.add(&logs[..logs.len().min(until - start + 1)], usual);
                turns.either
            };
            AShare {
                real: count(&real_logs) > 0,
                paths: path_logs.iter().map(count).sum::<usize>() as f64 / paths.count as f64,
            }
        });
    let joins: Vec<usize> = paths
        .runs
        .iter()
        .skip(1)
        .map(|drawn| drawn.run.from)
        .collect();
    let usual = |from: usize, to: usize| behind.usual(vix, (from, to));
    let after = |of: &[Vec<f64>]| {
        let mut after = HoursAfter::default();
        of.iter()
            .for_each(|logs| after.add(logs, (start, &joins), usual));
        after
    };
    let real_after = after(std::slice::from_ref(&real_logs));
    let came_so_far = so_far
        .logs()
        .windows(2)
        .map(|two| (two[1] - two[0]).powi(2));
    let came_so_far = came_so_far.sum::<f64>().sqrt();
    let kind = known.index().opened(known.hours().open).map(|opened| {
        let sizes = (came_so_far, usual(0, start));
        Kind::of((opened, known.evening().index), vix, sizes)
    });
    Some(Seen {
        kind,
        date: known.date(),
        start,
        days_left: known.day().days_left,
        vix,
        third: None,
        ended: way.ended,
        paths_ended: paths.halted,
        past_days: paths.runs.first().map(|run| [run.days, run.smile_days]),
        fewest_days: fewest(paths, RunDrawn::different_days),
        fewest_smile_days: fewest(paths, RunDrawn::different_smile_days),
        ends,
        whole: std::array::from_fn(|of| {
            Stands::among(each.iter().map(|whole| whole[of]), came[of])
        }),
        half_hours: half_hours(start, vix, &real_logs, &path_logs),
        fast_and_outside: AShare {
            real: fast(&came) && edges.leaves_out(moves(&real, last).ranked[0]),
            paths: fast_paths.count() as f64 / paths.count as f64,
        },
        turned,
        real_after,
        paths_after: after(&path_logs),
    })
}

fn fewest(paths: &Paths, of: impl Fn(&RunDrawn) -> f64) -> f64 {
    let each = paths.runs.iter().map(of);
    each.fold(f64::INFINITY, f64::min)
}

pub fn day_seen<D>(start: &Start<'_, D>) -> Option<Seen> {
    let seen = seen(start.known, start.behind, start.paths, start.way)?;
    Some(Seen {
        third: start.third(),
        ..seen
    })
}

struct Edges {
    lower: f64,
    upper: f64,
}

fn edges_of(values: &[f64]) -> Edges {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    let place = (values.len() / EDGE).max(1);
    Edges {
        lower: values[place - 1],
        upper: values[values.len() - place],
    }
}

impl Edges {
    fn leaves_out(&self, value: f64) -> bool {
        value < self.lower || value > self.upper
    }

    fn is_one_of_the_outer(&self, path: f64) -> bool {
        let below = self.lower.is_finite() && path <= self.lower;
        below || (self.upper.is_finite() && path >= self.upper)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/seen.rs"]
pub(crate) mod tests;
