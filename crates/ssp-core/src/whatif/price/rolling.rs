use super::Pricer;
use crate::archive::chain::columns::Side;
use crate::greeks::lanes::{WIDE, each};
use crate::view::atm::atm_of;

const PAISE: f64 = 100.0;

pub fn nearest_listed(strikes: &[i64], index: f64) -> Option<f64> {
    let spot = (index * PAISE).round();
    let place = spot.is_finite().then(|| atm_of(strikes, spot as i64).ok());
    Some(strikes[place??] as f64 / PAISE)
}

pub fn in_paise(strikes: &[f64]) -> Vec<i64> {
    let paise = strikes.iter().map(|strike| (strike * PAISE).round() as i64);
    paise.collect()
}

impl Pricer<'_> {
    pub fn rolling_straddle(&self, listed: &[f64]) -> Vec<f32> {
        let (listed, count) = (in_paise(listed), self.paths.count);
        let mut values = vec![f32::NAN; count * self.minutes.len()];
        for (at, column) in values.chunks_mut(count).enumerate() {
            for (part, some) in column.chunks_mut(WIDE).enumerate() {
                let path = |lane: usize| part * WIDE + lane.min(some.len() - 1);
                let stands = std::array::from_fn(|lane| self.path_at(path(lane), at));
                let of = |lane: usize| nearest_listed(&listed, stands[lane].spot);
                let strikes = each(|lane| of(lane).unwrap_or(f64::NAN));
                let of = |side| self.eight((side, strikes), at, &stands);
                let [calls, puts] = [Side::Call, Side::Put].map(of);
                for (lane, value) in some.iter_mut().enumerate() {
                    *value = calls[lane] as f32 + puts[lane] as f32;
                }
            }
        }
        values
    }
}
