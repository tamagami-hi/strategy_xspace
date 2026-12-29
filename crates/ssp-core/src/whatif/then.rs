use crate::whatif::along::Told;
use crate::whatif::behind::Run;
use crate::whatif::clock::Clock;
use crate::whatif::fades::{Read, UNREAD};
use crate::whatif::form::Way;
use crate::whatif::past::MARK_EVERY;
use crate::whatif::past_table::DayThen;
use crate::whatif::spot::MINUTE;
use crate::whatif::unread::unread_from;

const EVERY: usize = MARK_EVERY as usize;

#[derive(Debug, Clone, PartialEq)]
pub struct Then {
    pub(super) walk: usize,
    pub(super) left: Vec<f64>,
    heights: Vec<f64>,
    tilts: Vec<f64>,
    pub(super) small: Vec<Read>,
    pub(super) unread_from: usize,
    until: usize,
    after: f64,
}

pub(super) fn minutes_left(clock: &Clock, open: u64, last: usize) -> Vec<f64> {
    let second = |at: usize| open + at as u64 * MINUTE;
    (0..=last).map(|at| clock.left(second(at))).collect()
}

impl Then {
    pub fn unread(walk: usize) -> Self {
        Self {
            walk,
            left: vec![0.0],
            heights: Vec::new(),
            tilts: Vec::new(),
            small: vec![UNREAD],
            unread_from: 0,
            until: 0,
            after: 0.0,
        }
    }

    pub fn of(
        day: &DayThen<'_>,
        (walk, last): (usize, usize),
        (clock, open): (&Clock, u64),
    ) -> Self {
        let minutes = day.minutes();
        let left = minutes_left(clock, open, minutes.len() - 1);
        let marks = minutes
            .clone()
            .step_by(EVERY)
            .zip(left.iter().step_by(EVERY));
        let marks = marks.map(|(minute, left)| match day.smile(minute) {
            Some(smile) if *left > 0.0 && smile.height_left > 0.0 => {
                ((smile.height_left / left.sqrt()).ln(), smile.tilt)
            }
            _ => (f64::NAN, f64::NAN),
        });
        let (heights, tilts) = marks.unzip();
        let small = minutes.step_by(EVERY).map(|minute| {
            let smile = day.smile(minute);
            [
                day.gap(minute),
                smile.map(|smile| smile.tilt),
                smile.and_then(|smile| smile.bend),
            ]
        });
        let unread_from = unread_from(day.expiry(), usize::from(day.days_left()), open);
        let until = unread_from.min(last);
        let second = |at: usize| open + at as u64 * MINUTE;
        Self {
            walk,
            left,
            heights,
            tilts,
            small: small.collect(),
            unread_from,
            until,
            after: clock.between(second(until), second(last)),
        }
    }

    pub(super) fn is_read(&self) -> bool {
        !self.heights.is_empty()
    }

    pub(super) fn priced(&self, at: usize) -> Option<f64> {
        let (height, _) = self.read(at).filter(|_| at <= self.until)?;
        let weight = self.left[at] - self.left[self.until] + self.after;
        Some(height.exp() * weight.sqrt())
    }

    pub fn height(&self, at: usize) -> Option<f64> {
        self.stood(at).map(|(height, _)| height)
    }

    pub(super) fn stood(&self, at: usize) -> Option<(f64, f64)> {
        let (height, tilt) = self.read(at).filter(|_| at <= self.unread_from)?;
        Some((height.exp(), tilt))
    }

    fn read(&self, at: usize) -> Option<(f64, f64)> {
        let (below, beyond) = (at / EVERY, at % EVERY);
        let share = beyond as f64 / EVERY as f64;
        let line = |marks: &[f64]| {
            let low = *marks.get(below)?;
            match beyond {
                0 => Some(low),
                _ => Some(low + share * (marks.get(below + 1)? - low)),
            }
        };
        let (height, tilt) = (line(&self.heights)?, line(&self.tilts)?);
        (height.is_finite() && tilt.is_finite()).then_some((height, tilt))
    }

    pub fn own(
        &self,
        logs: &[f64],
        run: Run,
        told: impl Fn(usize, Way, (f64, f64)) -> Option<Told>,
    ) -> Option<Vec<f32>> {
        let mut own = Vec::with_capacity(run.to - run.from);
        let (mut since, mut last) = (run.from, 0.0);
        let read_to = run.to.min(self.unread_from).max(run.from);
        if read_to > run.from {
            let (then, tilt) = self.read(run.from)?;
            let next = (run.from / EVERY + 1) * EVERY;
            for mark in (next..read_to).step_by(EVERY).chain([read_to]) {
                let (now, _) = self.read(mark)?;
                let movement = logs[mark] - logs[run.from];
                let times = (self.left[run.from], self.left[mark]);
                let told = told(mark, Way::of(0.0, movement), times)?;
                let part = now - told.height(then.exp(), tilt, movement).ln();
                let steps = (mark - since) as f64;
                own.extend((1..=mark - since).map(|step| {
                    let share = step as f64 / steps;
                    (last + share * (part - last)).exp() as f32
                }));
                (since, last) = (mark, part);
            }
        }
        own.resize(run.to - run.from, last.exp() as f32);
        own.iter().all(|own| own.is_finite()).then_some(own)
    }
}
