use super::Pricer;
use crate::archive::chain::columns::Side;
use crate::view::atm::atm_of;
use std::ops::RangeInclusive;

const PAISE: f64 = 100.0;

pub fn nearest_listed(strikes: &[i64], level: f64) -> Option<f64> {
    let level = (level * PAISE).round();
    let place = level
        .is_finite()
        .then(|| atm_of(strikes, level as i64).ok());
    Some(strikes[place??] as f64 / PAISE)
}

pub fn in_paise(strikes: &[f64]) -> Vec<i64> {
    let paise = strikes.iter().map(|strike| (strike * PAISE).round() as i64);
    paise.collect()
}

pub(super) struct Nearest {
    strikes: Vec<f64>,
    halfway: Vec<i64>,
    reach: Option<RangeInclusive<i64>>,
}

impl Nearest {
    pub(super) fn of(listed: &[i64]) -> Self {
        let gap = |two: Option<&[i64; 2]>| two.map_or(0, |[lower, upper]| upper - lower);
        let ends = listed.first().zip(listed.last());
        let reach = ends.map(|(lowest, highest)| {
            let below = 2 * lowest - gap(listed.first_chunk());
            below..=2 * highest + gap(listed.last_chunk())
        });
        let strikes = listed.iter().map(|paise| *paise as f64 / PAISE);
        Self {
            strikes: strikes.collect(),
            halfway: listed.windows(2).map(|two| two.iter().sum()).collect(),
            reach,
        }
    }

    pub(super) fn near(&self, held: &mut usize, level: f64) -> f64 {
        let twice = ((level * PAISE).round() as i64).saturating_mul(2);
        let is_within = self.reach.as_ref().is_some_and(|of| of.contains(&twice));
        if level.is_nan() || !is_within {
            return f64::NAN;
        }
        while self.halfway.get(*held).is_some_and(|half| *half < twice) {
            *held += 1;
        }
        while *held > 0 && self.halfway[*held - 1] >= twice {
            *held -= 1;
        }
        self.strikes[*held]
    }
}

impl Pricer<'_> {
    pub fn rolling_straddle(&self, listed: &[f64]) -> Vec<f32> {
        let nearest = Nearest::of(&in_paise(listed));
        let mut held = vec![0; self.paths.count];
        self.each_sum([Side::Call, Side::Put], |path, stand| {
            nearest.near(&mut held[path], self.forward(stand))
        })
    }
}
