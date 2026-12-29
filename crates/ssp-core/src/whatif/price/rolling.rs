use super::Pricer;
use crate::archive::chain::columns::Side;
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
        let listed = in_paise(listed);
        self.each_sum([Side::Call, Side::Put], |stand| {
            nearest_listed(&listed, stand.spot).unwrap_or(f64::NAN)
        })
    }
}
