use crate::market_table::rows::MarketRow;
use std::collections::BTreeMap;

pub const MIN_SESSIONS: usize = 20;
pub const TREND_SESSIONS: usize = 20;
pub const VIX_BUCKET: &str = "vix_bucket";
pub const REALISED_VOL: &str = "realised_vol_tercile";
pub const TREND: &str = "trend";
pub const GAP: &str = "gap";
pub const TERCILES: [&str; 3] = ["low", "mid", "high"];
pub const TRENDS: [&str; 3] = ["up", "down", "flat"];
const GAPS: [&str; 3] = ["down", "flat", "up"];

pub fn labels_of(regime: &str) -> Option<&'static [&'static str]> {
    match regime {
        VIX_BUCKET | REALISED_VOL => Some(&TERCILES),
        TREND => Some(&TRENDS),
        _ => None,
    }
}

fn nearest_rank(sorted: &[f64], numerator: usize) -> f64 {
    sorted[(sorted.len() * numerator).div_ceil(3) - 1]
}

fn tercile<'l>(value: f64, history: &mut [f64], names: &[&'l str; 3]) -> Option<&'l str> {
    if history.len() < MIN_SESSIONS {
        return None;
    }
    history.sort_by(f64::total_cmp);
    let (lower, upper) = (nearest_rank(history, 1), nearest_rank(history, 2));
    Some(if value <= lower {
        names[0]
    } else if value > upper {
        names[2]
    } else {
        names[1]
    })
}

fn vix_bucket(before: &[MarketRow], vix_entry: Option<i64>) -> Option<&'static str> {
    let mut history: Vec<f64> = before
        .iter()
        .filter_map(|row| row.vix_close.map(|vix| vix as f64))
        .collect();
    tercile(vix_entry? as f64, &mut history, &TERCILES)
}

fn realised_vol(before: &[MarketRow]) -> Option<&'static str> {
    let previous = before.last()?.realised_var_1s?;
    let mut history: Vec<f64> = before
        .iter()
        .filter_map(|row| row.realised_var_1s)
        .collect();
    tercile(previous, &mut history, &TERCILES)
}

fn trend(before: &[MarketRow]) -> Option<&'static str> {
    let first = before.len().checked_sub(TREND_SESSIONS)?;
    let closes: Option<Vec<i64>> = before[first..].iter().map(|row| row.spot_close).collect();
    let closes = closes?;
    let previous = i128::from(*closes.last()?);
    let total: i128 = closes.iter().map(|close| i128::from(*close)).sum();
    let scaled = previous * TREND_SESSIONS as i128;
    Some(match scaled.cmp(&total) {
        std::cmp::Ordering::Greater => "up",
        std::cmp::Ordering::Less => "down",
        std::cmp::Ordering::Equal => "flat",
    })
}

fn signed_gap(open: i64, previous_close: i64) -> Option<f64> {
    (previous_close != 0).then(|| (open - previous_close) as f64 / previous_close as f64)
}

fn gap(before: &[MarketRow], spot_open: Option<i64>) -> Option<&'static str> {
    let previous = before.last()?.spot_close?;
    let today = signed_gap(spot_open?, previous)?;
    let mut history: Vec<f64> = before
        .windows(2)
        .filter_map(|pair| signed_gap(pair[1].spot_open?, pair[0].spot_close?))
        .collect();
    tercile(today, &mut history, &GAPS)
}

pub fn regime_labels(
    before: &[MarketRow],
    vix_entry: Option<i64>,
    spot_open: Option<i64>,
) -> BTreeMap<String, String> {
    [
        (VIX_BUCKET, vix_bucket(before, vix_entry)),
        (REALISED_VOL, realised_vol(before)),
        (TREND, trend(before)),
        (GAP, gap(before, spot_open)),
    ]
    .into_iter()
    .filter_map(|(regime, label)| Some((regime.to_string(), label?.to_string())))
    .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/regimes.rs"]
mod tests;
