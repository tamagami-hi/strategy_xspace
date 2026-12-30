use crate::whatif::behind::Behind;
use crate::whatif::by_kind::Kind;
use crate::whatif::closes::Closes;
use crate::whatif::fast::FAST;
use crate::whatif::hours_after::HoursAfter;
use crate::whatif::judging::Start;
use crate::whatif::known::Known;
use crate::whatif::luck::{Stands, bell_miss, miss};
use crate::whatif::mark::EDGE;
use crate::whatif::paths::{Paths, RunDrawn};
use crate::whatif::real_way::{Moves, RealWay, moves};
use crate::whatif::turns::{Turns, turns_until};
use crate::whatif::waking::{Middles, Morning, PathsWoke, Waking};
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
const CLOSE: usize = 2;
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
    pub few_began_alike: bool,
    pub fewest_days: f64,
    pub fewest_smile_days: f64,
    pub kind: Option<Kind>,
    pub waking: Option<Waking>,
    pub closes: Closes,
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

struct EndDrawn {
    minutes: usize,
    usual: f64,
    own: f64,
    paths: Moves,
    then: Vec<f64>,
}

impl EndDrawn {
    fn beside(&self, real: &Moves) -> AtTheEnd {
        let (usual, moved) = (self.usual, real.moved[0]);
        let missed = |values: &[f64]| miss(&mut values.to_vec(), moved) / usual;
        AtTheEnd {
            minutes: self.minutes,
            stands: Stands::among(self.paths.ranked.iter().copied(), real.ranked[0]),
            usual,
            real: moved,
            miss: missed(&self.paths.moved),
            rivals: [
                bell_miss(usual, moved) / usual,
                missed(&self.then),
                bell_miss(self.own, moved) / usual,
                moved.abs() / usual,
            ],
        }
    }
}

fn moved_in_five(start: usize, logs: &[f64], at: usize) -> Option<f64> {
    let (from, to) = (at - start, at - start + FIVE);
    Some((logs.get(to)? - logs.get(from)?).abs())
}

fn fives(start: usize, minutes: usize) -> impl Iterator<Item = usize> {
    (start.next_multiple_of(FIVE)..start + minutes.saturating_sub(FIVE)).step_by(FIVE)
}

struct Turning {
    until: usize,
    usual: f64,
    paths: f64,
}

impl Turning {
    fn count(logs: &[f64], minutes: usize, usual: f64) -> usize {
        let mut turns = Turns::default();
        turns.add(&logs[..logs.len().min(minutes + 1)], usual);
        turns.either
    }
}

pub struct Drawn<'a> {
    known: &'a Known,
    behind: &'a Behind,
    paths: &'a Paths,
    vix: f64,
    joins: Vec<usize>,
    kind: Option<Kind>,
    waking: Option<(Middles, Morning, PathsWoke)>,
    closes: Closes,
    ends: [Option<EndDrawn>; ENDS.len()],
    whole: Vec<[f64; WHOLE.len()]>,
    edges: Edges,
    fast_and_outside: f64,
    turning: Option<Turning>,
    fives: Vec<Option<f64>>,
    after: HoursAfter,
}

fn is_fast(whole: &[f64; WHOLE.len()]) -> bool {
    whole[0].max(whole[1]) >= FAST
}

impl<'a> Drawn<'a> {
    pub fn of(known: &'a Known, behind: &'a Behind, paths: &'a Paths) -> Option<Self> {
        let (start, vix) = (paths.from, known.india_vix()? / PERCENT);
        let so_far = crate::whatif::paths::today(known);
        let spots = paths.spots();
        let last = spots.minutes() - 1;
        let ends = ENDS.map(|(_, minutes)| {
            let is_asked = minutes.is_none_or(|minutes| minutes < last);
            let minutes = minutes.unwrap_or(last);
            let to = start + minutes;
            let alike = behind.alike().iter().map(|day| behind.walk(day));
            let alike = alike.filter(|walk| walk.holds(start, to));
            let size = behind.size(so_far.logs(), start, vix);
            is_asked.then(|| EndDrawn {
                minutes,
                usual: usual_move(vix, minutes),
                own: behind.usual(size, (start, to)),
                paths: moves(&spots, minutes),
                then: alike
                    .map(|walk| walk.logs()[to] - walk.logs()[start])
                    .collect(),
            })
        });
        let path_logs: Vec<Vec<f64>> = (0..paths.count).map(|path| logs(&spots, path)).collect();
        let each: Vec<[f64; WHOLE.len()]> = path_logs.iter().map(|logs| whole(logs)).collect();
        let Moves { ranked, moved } = moves(&spots, last);
        let closes = ranked;
        let edges = edges_of(&closes);
        let fast = each.iter().zip(&closes);
        let fast =
            fast.filter(|(whole, close)| is_fast(whole) && edges.is_one_of_the_outer(**close));
        let share = |count: usize| count as f64 / paths.count as f64;
        let turning = turns_until(known, behind, start).ok();
        let turning = turning
            .filter(|(until, _)| *until > start)
            .map(|(until, usual)| {
                let count = |logs: &Vec<f64>| Turning::count(logs, until - start, usual);
                Turning {
                    until,
                    usual,
                    paths: share(path_logs.iter().map(count).sum()),
                }
            });
        let five = |at: usize| {
            let drawn = path_logs.iter();
            let drawn = drawn.filter_map(|logs| Some(moved_in_five(start, logs, at)? / vix));
            let (sum, count) =
                drawn.fold((0.0, 0.0), |(sum, count), moved| (sum + moved, count + 1.0));
            (count > 0.0).then(|| sum / count)
        };
        let joins = paths.runs.iter().skip(1).map(|drawn| drawn.run.from);
        let came_so_far = so_far.logs().windows(2);
        let came_so_far = came_so_far.map(|two| (two[1] - two[0]).powi(2));
        let came_so_far = came_so_far.sum::<f64>().sqrt();
        let kind = known.index().opened(known.hours().open).map(|opened| {
            let sizes = (came_so_far, behind.usual(vix, (0, start)));
            Kind::of((opened, known.evening().index), vix, sizes)
        });
        let middles = Middles::of(behind.walks(), known.date(), (start, start + last));
        let waking = middles.map(|middles| {
            let morning = middles.morning(vix, so_far.squares(0, start).sqrt());
            (middles, morning, PathsWoke::of(&middles, &path_logs))
        });
        let taken = paths.runs.first().map_or(&[][..], |run| &run.taken);
        let mut drawn = Self {
            known,
            behind,
            paths,
            vix,
            joins: joins.collect(),
            kind,
            waking,
            closes: Closes::of(f64::from(spots.at(0)[0]), &moved, taken),
            ends,
            fast_and_outside: share(fast.count()),
            whole: each,
            edges,
            turning,
            fives: fives(start, spots.minutes()).map(five).collect(),
            after: HoursAfter::default(),
        };
        drawn.after = drawn.hours_after(&path_logs);
        Some(drawn)
    }

    fn hours_after(&self, of: &[Vec<f64>]) -> HoursAfter {
        let usual = |from: usize, to: usize| self.behind.usual(self.vix, (from, to));
        let mut after = HoursAfter::default();
        of.iter()
            .for_each(|logs| after.add(logs, (self.paths.from, &self.joins), usual));
        after
    }

    fn half_hours(&self, real: &[f64]) -> Vec<HalfHour> {
        let start = self.paths.from;
        let mut found: Vec<HalfHour> = Vec::new();
        for (at, drawn) in fives(start, real.len()).zip(&self.fives) {
            let Some(came) = moved_in_five(start, real, at) else {
                continue;
            };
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
            if let Some((last, drawn)) = found.last_mut().zip(*drawn) {
                last.real += came / self.vix;
                last.paths += drawn;
            }
        }
        found
    }

    pub fn beside(&self, way: &RealWay) -> Seen {
        let (paths, start) = (self.paths, self.paths.from);
        let real = way.column();
        let real_logs = logs(&real, 0);
        let came = whole(&real_logs);
        let ends = self.ends.each_ref();
        let ends = ends.map(|end| {
            end.as_ref()
                .map(|end| end.beside(&moves(&real, end.minutes)))
        });
        let close = moves(&real, paths.minutes() - 1).ranked[0];
        let turned = self.turning.as_ref().map(|turning| AShare {
            real: Turning::count(&real_logs, turning.until - start, turning.usual) > 0,
            paths: turning.paths,
        });
        Seen {
            kind: self.kind,
            waking: self.waking.map(|(middles, morning, paths)| Waking {
                morning,
                real: middles.woke(&real_logs),
                paths,
                closed: ends[CLOSE].map(|end| end.stands),
            }),
            closes: self.closes.clone(),
            date: self.known.date(),
            start,
            days_left: self.known.day().days_left,
            vix: self.vix,
            third: None,
            ended: way.ended,
            paths_ended: paths.halted,
            past_days: paths.runs.first().map(|run| [run.days, run.smile_days]),
            few_began_alike: paths.few_began_alike,
            fewest_days: fewest(paths, RunDrawn::different_days),
            fewest_smile_days: fewest(paths, RunDrawn::different_smile_days),
            ends,
            whole: std::array::from_fn(|of| {
                Stands::among(self.whole.iter().map(|whole| whole[of]), came[of])
            }),
            half_hours: self.half_hours(&real_logs),
            fast_and_outside: AShare {
                real: is_fast(&came) && self.edges.leaves_out(close),
                paths: self.fast_and_outside,
            },
            turned,
            real_after: self.hours_after(std::slice::from_ref(&real_logs)),
            paths_after: self.after,
        }
    }
}

pub fn seen(known: &Known, behind: &Behind, paths: &Paths, way: &RealWay) -> Option<Seen> {
    Some(Drawn::of(known, behind, paths)?.beside(way))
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
