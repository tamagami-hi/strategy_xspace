use super::value::Metric;
use crate::results::equity::EquityPoint;
use std::collections::BTreeSet;
use time::Date;

pub fn intraday_max_drawdown(path: &[EquityPoint], kept: &BTreeSet<Date>) -> Metric {
    let (mut before, mut equity, mut peak, mut deepest) = (0i128, 0i128, 0i128, 0i128);
    let mut walked = 0usize;
    for point in path {
        let now = i128::from(point.equity);
        if kept.contains(&point.date) {
            walked += 1;
            equity += now - before;
            peak = peak.max(equity);
            deepest = deepest.max(peak - equity);
        }
        before = now;
    }
    let depth = (walked > 0).then(|| i64::try_from(deepest).ok()).flatten();
    Metric::paise(depth, walked)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/intraday.rs"]
mod tests;
