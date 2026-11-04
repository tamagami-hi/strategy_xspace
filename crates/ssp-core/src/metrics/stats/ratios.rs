use super::drawdowns::max_drawdown;
use super::moments::{autocorrelation, mean, sample_sd};

const PERCENT: f64 = 100.0;

pub fn daily_sharpe(excess: &[f64]) -> Option<f64> {
    let deviation = sample_sd(excess)?;
    (deviation > 0.0).then_some(mean(excess)? / deviation)
}

pub fn sharpe(excess: &[f64], sessions_per_year: f64) -> Option<f64> {
    Some(daily_sharpe(excess)? * sessions_per_year.sqrt())
}

pub fn lo_scale(sessions_per_year: f64, autocorrelations: &[f64]) -> Option<f64> {
    let weighted: f64 = autocorrelations
        .iter()
        .enumerate()
        .map(|(place, rho)| (sessions_per_year - (place + 1) as f64, rho))
        .take_while(|(weight, _)| *weight > 0.0)
        .map(|(weight, rho)| weight * rho)
        .sum();
    let radicand = sessions_per_year + 2.0 * weighted;
    (sessions_per_year > 0.0 && radicand > 0.0).then(|| sessions_per_year / radicand.sqrt())
}

pub fn sharpe_lo(excess: &[f64], sessions_per_year: f64, lags: usize) -> Option<f64> {
    let autocorrelations: Option<Vec<f64>> =
        (1..=lags).map(|lag| autocorrelation(excess, lag)).collect();
    Some(daily_sharpe(excess)? * lo_scale(sessions_per_year, &autocorrelations?)?)
}

pub fn sortino(excess: &[f64], sessions_per_year: f64) -> Option<f64> {
    if excess.len() < 2 {
        return None;
    }
    let squares: f64 = excess.iter().map(|value| value.min(0.0).powi(2)).sum();
    let downside = (squares / excess.len() as f64).sqrt();
    (downside > 0.0).then_some(mean(excess)? / downside * sessions_per_year.sqrt())
}

pub fn calmar(pnl: &[i64], sessions_per_year: f64) -> Option<f64> {
    let deepest = positive_drawdown(pnl)?;
    Some(sessions_per_year * total(pnl) as f64 / pnl.len() as f64 / deepest)
}

pub fn omega(pnl: &[i64], threshold: i64) -> Option<f64> {
    let beyond = |value: &i64| i128::from(*value) - i128::from(threshold);
    let gains: i128 = pnl.iter().map(beyond).filter(|gap| *gap > 0).sum();
    let losses: i128 = pnl.iter().map(beyond).filter(|gap| *gap < 0).sum();
    (losses < 0).then(|| gains as f64 / losses.unsigned_abs() as f64)
}

pub fn gain_to_pain(monthly: &[i128]) -> Option<f64> {
    let pain: i128 = monthly.iter().copied().filter(|month| *month < 0).sum();
    (pain < 0).then(|| monthly.iter().sum::<i128>() as f64 / pain.unsigned_abs() as f64)
}

pub fn recovery_factor(pnl: &[i64]) -> Option<f64> {
    let deepest = positive_drawdown(pnl)?;
    Some(total(pnl) as f64 / deepest)
}

pub fn ulcer_index(pnl: &[i64], capital: i64) -> Option<f64> {
    if pnl.is_empty() || capital <= 0 {
        return None;
    }
    let (mut equity, mut peak, mut squares) = (0i128, 0i128, 0.0f64);
    for net in pnl {
        equity += i128::from(*net);
        peak = peak.max(equity);
        squares += (PERCENT * (peak - equity) as f64 / capital as f64).powi(2);
    }
    Some((squares / pnl.len() as f64).sqrt())
}

pub fn ulcer_performance(excess: &[f64], sessions_per_year: f64, ulcer: f64) -> Option<f64> {
    (ulcer > 0.0).then_some(PERCENT * sessions_per_year * mean(excess)? / ulcer)
}

fn total(pnl: &[i64]) -> i128 {
    pnl.iter().map(|net| i128::from(*net)).sum()
}

fn positive_drawdown(pnl: &[i64]) -> Option<f64> {
    max_drawdown(pnl)
        .filter(|deepest| *deepest > 0)
        .map(|deepest| deepest as f64)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/ratios.rs"]
mod tests;
