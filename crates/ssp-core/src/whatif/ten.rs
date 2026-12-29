use crate::whatif::cloud::{Columns, edges};
use crate::whatif::judging::Start;
use crate::whatif::luck::miss;
use crate::whatif::paths::{Paths, onward};
use crate::whatif::played::PlayedDay;
use crate::whatif::ranked::{Came, FALLS_BY, FIRST, Form, Kept, Ranked, ranked, score};
use crate::whatif::real_way::RealWay;
use crate::whatif::seen::usual_move;
use crate::whatif::spot::MINUTE;
use crate::whatif::stacks::one_a_past_day;
use crate::whatif::vix_along::vix_along;
use time::Date;

const EVERY: usize = 15;
const PERCENT: f64 = 100.0;
const ALREADY_DRAWN: usize = 1;
pub const SCORES: [u8; 5] = [20, 40, 55, 75, 90];
pub const LATER: [Option<usize>; 3] = [Some(15), Some(60), None];

#[derive(Debug, Clone, PartialEq)]
pub struct KeptPicture {
    pub paths: Paths,
    pub way: RealWay,
    pub vix: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Worth {
    pub paths: usize,
    pub away: [(f64, usize); LATER.len()],
}

#[derive(Debug, Clone, PartialEq)]
pub struct TenSeen {
    pub date: Date,
    pub days_left: usize,
    pub third: Option<usize>,
    pub read_at: usize,
    pub first: [f64; Form::ALL.len()],
    pub first_as_drawn: [f64; Form::ALL.len()],
    pub as_they_stand: [f64; Form::ALL.len()],
    pub nearest: f64,
    pub nearest_as_drawn: f64,
    pub by_chance: f64,
    pub weighed: [f64; Form::ALL.len()],
    pub worth: [[Worth; SCORES.len() + 1]; Form::ALL.len()],
}

struct Later<'a> {
    real: &'a [f64],
    minutes: &'a [usize],
    vix: f64,
}

impl KeptPicture {
    pub fn of<D: PlayedDay>(start: &Start<'_, D>) -> Self {
        let (known, paths) = (start.known, start.paths.clone());
        let ends = (0..paths.minutes()).map(|minute| known.second() + minute as u64 * MINUTE);
        Self {
            vix: ends.map(|ends| start.day.closes(ends).vix).collect(),
            way: start.way.clone(),
            paths,
        }
    }
}

impl Later<'_> {
    fn miss(&self, of: impl Fn(usize) -> Vec<f64>) -> f64 {
        let each = self.minutes.iter().zip(self.real);
        let each = each.map(|(minute, real)| {
            let mut moved = of(*minute);
            miss(&mut moved, *real) / usual_move(self.vix, *minute)
        });
        each.sum::<f64>() / self.minutes.len() as f64
    }

    fn weighed(&self, weights: &[f64], of: impl Fn(usize) -> Vec<f64>) -> f64 {
        let each = self.minutes.iter().zip(self.real);
        let each = each.map(|(minute, real)| {
            weighed_miss(&of(*minute), weights, *real) / usual_move(self.vix, *minute)
        });
        each.sum::<f64>() / self.minutes.len() as f64
    }
}

pub fn weighed_miss(values: &[f64], weights: &[f64], real: f64) -> f64 {
    let known = values.iter().zip(weights);
    let mut known: Vec<(f64, f64)> = known
        .filter(|(value, weight)| !value.is_nan() && **weight > 0.0)
        .map(|(value, weight)| (*value, *weight))
        .collect();
    known.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all: f64 = known.iter().map(|(_, weight)| weight).sum();
    let own: f64 = known.iter().map(|(_, weight)| weight * weight).sum();
    let (mut before, mut away, mut apart) = (0.0, 0.0, 0.0);
    for (value, weight) in &known {
        away += weight * (value - real).abs();
        apart += weight * value * (2.0 * before + weight - all);
        before += weight;
    }
    away / all - apart / (all * all - own)
}

fn moved(columns: &Columns<'_>, path: usize, from: usize, to: usize) -> f64 {
    let level = |minute: usize| f64::from(columns.at(minute)[path]);
    let last = (from..=to).rev().map(level).find(|level| !level.is_nan());
    last.map_or(f64::NAN, |last| (last / level(from)).ln())
}

fn weights(away: &[f64]) -> Vec<f64> {
    let nearest = away.iter().copied().fold(f64::INFINITY, f64::min);
    let of = |away: &f64| match away.is_nan() {
        true => 0.0,
        false => (FALLS_BY * (nearest * nearest - away * away)).exp(),
    };
    away.iter().map(of).collect()
}

fn of_scores(score: u8) -> usize {
    SCORES.iter().filter(|least| score >= **least).count()
}

struct Reading<'a> {
    kept: Columns<'a>,
    read_at: usize,
    now: f64,
    came: &'a dyn Fn(usize) -> Option<f64>,
    last: usize,
}

impl Reading<'_> {
    fn moves_on(&self, paths: &[usize], minute: usize) -> Vec<f64> {
        let to = self.read_at + minute;
        let each = paths.iter();
        each.map(|path| moved(&self.kept, *path, self.read_at, to))
            .collect()
    }

    fn as_they_stand(&self, paths: &[usize], minute: usize) -> Vec<f64> {
        let beside = |path: &usize| (f64::from(self.kept.at(self.read_at)[*path]) / self.now).ln();
        let moved = self.moves_on(paths, minute).into_iter().zip(paths);
        moved.map(|(moved, path)| moved + beside(path)).collect()
    }

    fn worth(&self, ranked: &Ranked, vix: f64) -> [Worth; SCORES.len() + 1] {
        let mut worth = [Worth::default(); SCORES.len() + 1];
        let every: Vec<usize> = (0..self.kept.paths()).collect();
        for (at, later) in LATER.iter().enumerate() {
            let minute = later.unwrap_or(self.last - self.read_at);
            let to = self.read_at + minute;
            let Some(real) = (self.came)(to).filter(|_| to <= self.last) else {
                continue;
            };
            let real = (real / self.now).ln();
            let usual = usual_move(vix, minute);
            for (path, moved) in self.moves_on(&every, minute).into_iter().enumerate() {
                if moved.is_nan() || ranked.away[path].is_nan() {
                    continue;
                }
                let held = &mut worth[of_scores(score(ranked.away[path]))];
                held.away[at].0 += (moved - real).abs() / usual;
                held.away[at].1 += 1;
                held.paths = held.paths.max(held.away[at].1);
            }
        }
        worth
    }
}

fn nearest_now(kept: &Columns<'_>, first_days: &[u32], minute: usize, real: f64) -> Vec<usize> {
    let levels = kept.at(minute).iter();
    let away: Vec<f64> = levels
        .map(|level| (f64::from(*level) - real).abs())
        .collect();
    let mut nearest = one_a_past_day(&away, first_days);
    nearest.truncate(FIRST);
    nearest
}

pub fn ten_seen<D>(picture: &KeptPicture, fresh: &Start<'_, D>) -> Option<TenSeen> {
    let read_at = fresh.paths.from.checked_sub(picture.paths.from)?;
    let (kept, came) = (picture.paths.spots(), picture.way.column());
    let vix = fresh.known.india_vix()? / PERCENT;
    let level = |minute: usize| {
        let ended = picture.way.ended.is_some_and(|ended| minute > ended);
        (!ended && minute < came.minutes()).then(|| f64::from(came.at(minute)[0]))
    };
    let now = level(read_at)?;
    let last = picture.way.ended.unwrap_or(came.minutes() - 1);
    let minutes: Vec<usize> = (EVERY..=last.checked_sub(read_at)?)
        .step_by(EVERY)
        .collect();
    let real = minutes.iter().map(|minute| level(read_at + minute));
    let real: Vec<f64> = real
        .map(|level| Some((level? / now).ln()))
        .collect::<Option<_>>()?;
    let later = Later {
        real: &real,
        minutes: &minutes,
        vix,
    };
    let index: Vec<Option<f64>> = (0..=read_at).map(level).collect();
    let around = edges(&kept);
    let beside = Kept::of(&picture.paths, &around);
    let first_days = &picture.paths.runs.first()?.taken;
    let vix_came = picture.vix.first().copied().flatten();
    let vix_came = vix_came.zip(picture.vix.get(read_at).copied().flatten());
    let along = vix_along(&picture.paths, fresh.behind, read_at);
    let came = Came {
        index: &index,
        vix: vix_came.map(|(then, now)| ((now / then).ln(), &along[..])),
    };
    let reading = Reading {
        kept,
        read_at,
        now,
        came: &level,
        last,
    };
    let every: Vec<usize> = (0..kept.paths()).collect();
    let mut found = Vec::with_capacity(Form::ALL.len());
    for form in Form::ALL {
        found.push(ranked(form, (&beside, first_days), &came).ok()?);
    }
    let each = |of: &dyn Fn(&Ranked) -> f64| std::array::from_fn(|form| of(&found[form]));
    let nearest = nearest_now(&kept, first_days, read_at, now);
    let spots = fresh.paths.spots();
    let few = |paths: &Vec<usize>| paths.len() < FIRST;
    if minutes.is_empty() || few(&nearest) || found.iter().any(|ranked| few(&ranked.first)) {
        return None;
    }
    let named = found.iter().flat_map(|ranked| &ranked.first);
    let named: Vec<usize> = named.chain(&nearest).copied().collect();
    let again = (&picture.paths, &named[..], ALREADY_DRAWN);
    let again = onward(fresh.known, fresh.behind, fresh.dialled, again).ok()?;
    let again = again.spots();
    let made_anew = |set: usize| {
        later.miss(|minute| {
            let paths = set * FIRST..(set + 1) * FIRST;
            paths.map(|path| moved(&again, path, 0, minute)).collect()
        })
    };
    Some(TenSeen {
        date: fresh.known.date(),
        days_left: fresh.known.day().days_left,
        third: fresh.third(),
        read_at: fresh.paths.from,
        first: std::array::from_fn(made_anew),
        first_as_drawn: each(&|ranked| {
            later.miss(|minute| reading.moves_on(&ranked.first, minute))
        }),
        as_they_stand: each(&|ranked| {
            later.miss(|minute| reading.as_they_stand(&ranked.first, minute))
        }),
        nearest: made_anew(Form::ALL.len()),
        nearest_as_drawn: later.miss(|minute| reading.moves_on(&nearest, minute)),
        by_chance: later.miss(|minute| {
            let paths = 0..spots.paths();
            paths.map(|path| moved(&spots, path, 0, minute)).collect()
        }),
        weighed: each(&|ranked| {
            let weights = weights(&ranked.away);
            later.weighed(&weights, |minute| reading.moves_on(&every, minute))
        }),
        worth: std::array::from_fn(|form| reading.worth(&found[form], vix)),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ten.rs"]
mod tests;
