use super::distribution::{beta_quantile, normal_cdf, normal_quantile};
use super::moments::{kurtosis, mean, skew};
use super::ratios::daily_sharpe;

const NEWEY_WEST_SCALE: f64 = 4.0;
const NEWEY_WEST_BASE: f64 = 100.0;
const NEWEY_WEST_POWER: f64 = 2.0 / 9.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharpeSample {
    pub daily_sharpe: f64,
    pub skew: f64,
    pub kurtosis: f64,
    pub sessions: usize,
}

impl SharpeSample {
    pub fn of(excess: &[f64]) -> Option<Self> {
        Some(Self {
            daily_sharpe: daily_sharpe(excess)?,
            skew: skew(excess)?,
            kurtosis: kurtosis(excess)?,
            sessions: excess.len(),
        })
    }

    pub fn se_lo(&self) -> Option<f64> {
        (self.sessions > 0)
            .then(|| ((1.0 + self.daily_sharpe.powi(2) / 2.0) / self.sessions as f64).sqrt())
    }

    pub fn se_mertens_opdyke(&self) -> Option<f64> {
        let spread = self.spread()?;
        (self.sessions > 1).then(|| (spread / (self.sessions - 1) as f64).sqrt())
    }

    pub fn probabilistic(&self, benchmark: f64) -> Option<f64> {
        let error = self.se_mertens_opdyke()?;
        Some(normal_cdf((self.daily_sharpe - benchmark) / error))
    }

    pub fn min_track_record(&self, benchmark: f64, confidence: f64) -> Option<f64> {
        let edge = self.daily_sharpe - benchmark;
        let z = normal_quantile(confidence)?;
        (edge > 0.0).then_some(1.0 + self.spread()? * (z / edge).powi(2))
    }

    fn spread(&self) -> Option<f64> {
        let ratio = self.daily_sharpe;
        let spread = 1.0 - self.skew * ratio + (self.kurtosis - 1.0) / 4.0 * ratio.powi(2);
        (spread > 0.0).then_some(spread)
    }
}

pub fn newey_west_lags(sessions: usize) -> usize {
    let ratio = sessions as f64 / NEWEY_WEST_BASE;
    (NEWEY_WEST_SCALE * ratio.powf(NEWEY_WEST_POWER)).floor() as usize
}

pub fn newey_west_t(values: &[f64], lags: usize) -> Option<f64> {
    if values.len() < 2 || lags >= values.len() {
        return None;
    }
    let centre = mean(values)?;
    let size = values.len() as f64;
    let deviations: Vec<f64> = values.iter().map(|value| value - centre).collect();
    let cross = |lag: usize| -> f64 {
        let products = deviations.iter().zip(&deviations[lag..]);
        products.map(|(early, late)| early * late).sum::<f64>() / size
    };
    let weighted: f64 = (1..=lags)
        .map(|lag| (1.0 - lag as f64 / (lags + 1) as f64) * cross(lag))
        .sum();
    let long_run = cross(0) + 2.0 * weighted;
    (long_run > 0.0).then(|| centre / (long_run / size).sqrt())
}

pub fn clopper_pearson(successes: usize, trials: usize, confidence: f64) -> Option<(f64, f64)> {
    if trials == 0 || successes > trials || !(confidence > 0.0 && confidence < 1.0) {
        return None;
    }
    let tail = (1.0 - confidence) / 2.0;
    let (wins, losses) = (successes as f64, (trials - successes) as f64);
    let low = if successes == 0 {
        0.0
    } else {
        beta_quantile(tail, wins, losses + 1.0)?
    };
    let high = if successes == trials {
        1.0
    } else {
        beta_quantile(1.0 - tail, wins + 1.0, losses)?
    };
    Some((low, high))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/inference.rs"]
mod tests;
