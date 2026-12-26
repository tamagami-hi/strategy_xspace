use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Run, runs};
use crate::whatif::errors::Dialled;
use crate::whatif::halt::Halts;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::Paths;
use crate::whatif::spot::{MINUTE, holds_an_auction};
use time::Date;

const PERCENT: f64 = 100.0;
const TENTHS: usize = 10;
const ONE_IN: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ordinary {
    FallsClearly,
    FallsALittle,
    Stays,
    RisesALittle,
    RisesClearly,
}

impl Ordinary {
    pub const ALL: [Self; 5] = [
        Self::FallsClearly,
        Self::FallsALittle,
        Self::Stays,
        Self::RisesALittle,
        Self::RisesClearly,
    ];

    pub fn tenth(self) -> usize {
        2 * self as usize + 1
    }

    pub fn of(tenth: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.tenth() == tenth)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wanted {
    Ordinary(Ordinary),
    Target { level: f64, second: u64 },
    Move { percent: f64 },
    Day { date: Date, sized: bool, gap: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoLine {
    #[error("the exchange would halt trading before the line gets there, or no path lives to it")]
    OutOfReach,
    #[error("{0} does not lie before the day that is drawn")]
    DayAfterTheStart(Date),
    #[error("{0} is not held whole enough to be laid on this start")]
    Unread(Date),
    #[error(transparent)]
    NotKnown(#[from] NotKnown),
}

impl NoLine {
    pub fn name(self) -> &'static str {
        match self {
            Self::OutOfReach => "line_out_of_reach",
            Self::DayAfterTheStart(_) => "day_after_the_start",
            Self::Unread(_) => "unread",
            Self::NotKnown(why) => why.name(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub line: Paths,
    pub reached_by: Option<usize>,
}

impl Added {
    pub fn is_pushed(&self, paths: usize) -> bool {
        self.reached_by
            .is_some_and(|reached| reached * ONE_IN < paths)
    }
}

pub struct Adds<'a> {
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub dialled: &'a dyn Dialled,
    pub paths: &'a Paths,
}

fn ended(mut moved: Vec<f64>, stops: Option<usize>) -> Vec<f64> {
    if let Some(stops) = stops {
        moved[stops + 1..].fill(f64::NAN);
    }
    moved
}

impl Adds<'_> {
    pub fn line(&self, wanted: Wanted) -> Result<Added, NoLine> {
        let close = self.paths.minutes() - 1;
        match wanted {
            Wanted::Ordinary(kind) => Ok(Added {
                line: self.paths.only(&[self.closing(kind)]),
                reached_by: None,
            }),
            Wanted::Target { level, second } => self.bent(level, self.goal(second)?),
            Wanted::Move { percent } => self.bent(self.start() * (1.0 + percent / PERCENT), close),
            Wanted::Day { date, sized, gap } => self.named(date, (sized, gap)),
        }
    }

    fn start(&self) -> f64 {
        self.known.moment().index
    }

    fn closing(&self, kind: Ordinary) -> usize {
        let ends = self.paths.spots().stood_by(self.paths.minutes() - 1);
        let mut paths: Vec<usize> = (0..ends.len()).collect();
        paths.sort_by(|a, b| ends[*a].total_cmp(&ends[*b]));
        let place = (kind.tenth() * ends.len()).div_ceil(TENTHS) - 1;
        paths[place]
    }

    fn goal(&self, second: u64) -> Result<usize, NoLine> {
        let ahead = second.checked_sub(self.known.second());
        let ahead = ahead.filter(|ahead| *ahead > 0 && ahead.is_multiple_of(MINUTE));
        let minute = ahead.map(|ahead| (ahead / MINUTE) as usize);
        let minute = minute.filter(|minute| *minute < self.paths.minutes());
        minute.ok_or(NoLine::OutOfReach)
    }

    fn bent(&self, level: f64, goal: usize) -> Result<Added, NoLine> {
        if !(level.is_finite() && level > 0.0) {
            return Err(NoLine::OutOfReach);
        }
        let there = self.paths.spot(goal);
        let away = |path: &usize| (f64::from(there[*path]) / level).ln().abs();
        let mut nearest: Vec<usize> = (0..there.len())
            .filter(|path| !there[*path].is_nan())
            .collect();
        nearest.sort_by(|a, b| away(a).total_cmp(&away(b)));
        let (shares, halts) = (self.shares(goal), Halts::of(self.known));
        let mut bent = nearest.into_iter().filter_map(|path| {
            let missing = (level / f64::from(there[path])).ln();
            let moved = self.with_a_bend(path, missing, &shares);
            let stops = self.stops(&halts, &moved);
            stops
                .is_none_or(|stops| stops > goal)
                .then(|| (path, ended(moved, stops)))
        });
        let (path, moved) = bent.next().ok_or(NoLine::OutOfReach)?;
        Ok(Added {
            line: self.followed(&moved, |at, run| self.own_part(path, at, run))?,
            reached_by: Some(self.reached_by(level, goal)),
        })
    }

    fn shares(&self, goal: usize) -> Vec<f64> {
        let from = self.paths.from;
        let whole = self.behind.between(from, from + goal);
        let share = |minute: usize| self.behind.between(from, from + minute.min(goal)) / whole;
        (0..self.paths.minutes()).map(share).collect()
    }

    fn reached_by(&self, level: f64, goal: usize) -> usize {
        let start = self.start();
        let beyond = |stood: &&f32| match level < start {
            true => f64::from(**stood) <= level,
            false => f64::from(**stood) >= level,
        };
        let stood = self.paths.spots().stood_by(goal);
        stood.iter().filter(beyond).count()
    }

    fn with_a_bend(&self, path: usize, missing: f64, shares: &[f64]) -> Vec<f64> {
        let start = self.start().ln();
        let levels = self.paths.spots().path(path).into_iter().zip(shares);
        let moved = levels.skip(1);
        let moved = moved.map(|(level, share)| f64::from(level).ln() - start + missing * share);
        std::iter::once(0.0).chain(moved).collect()
    }

    fn stops(&self, halts: &Halts, moved: &[f64]) -> Option<usize> {
        let mut ahead = moved.iter().enumerate().skip(1);
        let stopped = ahead.find(|(minute, moved)| {
            let level = self.start() * moved.exp();
            halts.stop(level, self.known.minute() + *minute as u16)
        });
        stopped.map(|(minute, _)| minute)
    }

    fn own_part(&self, path: usize, at: usize, run: Run) -> Option<Vec<f32>> {
        let day = self.paths.runs.get(at)?.taken[path] as usize;
        let then = &self.behind.alike()[day];
        Some(self.behind.lent(then, run, run.from, self.dialled)?.own)
    }

    fn followed(
        &self,
        moved: &[f64],
        own_part: impl Fn(usize, Run) -> Option<Vec<f32>>,
    ) -> Result<Paths, NoLine> {
        let (cut, vix) = (self.known.cut(), self.known.evening().vix);
        let (from, start) = (self.paths.from, self.start());
        let mut columns = [start, cut.height, 1.0].map(|value| vec![value as f32]);
        let (mut height, mut grown, mut last) = (cut.height, 1.0, 0.0);
        let runs = runs(from, self.behind.close(), self.behind.form.run);
        for (at, run) in runs.into_iter().enumerate() {
            let told = self.behind.told(run, self.dialled, vix);
            let told = told.ok_or(NotKnown::NoRule)?;
            let own = own_part(at, run);
            let (began, stood) = ((height, grown), last);
            for (place, told) in told.iter().enumerate() {
                let now = moved[run.from - from + place + 1];
                last = if now.is_nan() { last } else { now };
                let own = own.as_ref().map_or(1.0, |own| f64::from(own[place]));
                (height, grown) = Told::stands(told, began, (cut.tilt, last - stood), own);
                let stands = match now.is_nan() {
                    true => [f64::NAN; 3],
                    false => [start * now.exp(), height, grown],
                };
                for (column, value) in columns.iter_mut().zip(stands) {
                    column.push(value as f32);
                }
            }
        }
        Ok(Paths::of(from, 1, columns))
    }

    fn named(&self, date: Date, (sized, gap): (bool, bool)) -> Result<Added, NoLine> {
        if date >= self.known.date() {
            return Err(NoLine::DayAfterTheStart(date));
        }
        let unread = NoLine::Unread(date);
        let (walk, before) = self.behind.named(date).ok_or(unread)?;
        let from = self.paths.from;
        let held = |at: usize| walk.holds(at, at).then(|| walk.logs()[at]);
        let vix = self.known.india_vix().ok_or(NotKnown::NoVix)? / PERCENT;
        let times = |at: usize| match sized {
            true => walk.vix(at).map(|then| vix / then),
            false => Some(1.0),
        };
        let opened = match gap {
            true => {
                let before = before.filter(|before| !holds_an_auction(before.date));
                let before = before.filter(|before| before.holds(before.last(), before.last()));
                let evening = before.map(|before| before.logs()[before.last()]);
                let (opened, evening) = held(0).zip(evening).ok_or(unread)?;
                times(0).ok_or(unread)? * (opened - evening)
            }
            false => 0.0,
        };
        let (stood, times) = held(from).zip(times(from)).ok_or(unread)?;
        let moved = (0..self.paths.minutes()).map(|minute| match minute {
            0 => 0.0,
            _ => held(from + minute).map_or(f64::NAN, |now| opened + times * (now - stood)),
        });
        let moved: Vec<f64> = moved.collect();
        let stops = self.stops(&Halts::of(self.known), &moved);
        Ok(Added {
            line: self.followed(&ended(moved, stops), |_, _| None)?,
            reached_by: None,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/added.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/added_day.rs"]
mod day_tests;
