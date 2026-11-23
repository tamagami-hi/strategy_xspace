use super::stats::relation::{beta, correlation};
use super::value::{Metric, Unit};
use crate::results::daily::DailyRow;
use crate::results::view::{ViewDay, ViewTrade};

pub const INDEX_UNDERLYING: &str = "NIFTY";

#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkFigures {
    pub corr_index_oc: Metric,
    pub corr_vix_change: Metric,
    pub beta_index: Metric,
}

pub fn trades_the_index(kept: &[ViewTrade]) -> bool {
    !kept.is_empty()
        && kept
            .iter()
            .all(|viewed| viewed.trade.underlying == INDEX_UNDERLYING)
}

pub fn benchmark_figures(days: &[ViewDay], trades_index: bool) -> BenchmarkFigures {
    let (pnl, index) = paired(days, open_to_close);
    let (vix_pnl, vix) = paired(days, vix_change);
    let known = !days
        .iter()
        .any(|view| view.kept && view.day.net_pnl.is_none());
    let shown = |value: Option<f64>| value.filter(|_| trades_index && known);
    BenchmarkFigures {
        corr_index_oc: Metric::real(shown(correlation(&pnl, &index)), pnl.len(), Unit::Number),
        corr_vix_change: Metric::real(
            shown(correlation(&vix_pnl, &vix)),
            vix_pnl.len(),
            Unit::Number,
        ),
        beta_index: Metric::real(shown(beta(&pnl, &index)), pnl.len(), Unit::Number),
    }
}

fn paired(days: &[ViewDay], market: fn(&DailyRow) -> Option<f64>) -> (Vec<f64>, Vec<f64>) {
    days.iter()
        .filter(|view| !view.day.status.is_gap())
        .filter_map(|view| {
            let net = view.day.net_pnl.filter(|_| view.kept).unwrap_or(0);
            Some((net as f64, market(&view.day)?))
        })
        .unzip()
}

fn open_to_close(day: &DailyRow) -> Option<f64> {
    let (open, close) = day.spot_open.zip(day.spot_close)?;
    (open > 0).then(|| (close - open) as f64 / open as f64)
}

fn vix_change(day: &DailyRow) -> Option<f64> {
    let (open, close) = day.vix_open.zip(day.vix_close)?;
    Some((close - open) as f64)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/benchmark.rs"]
mod tests;
