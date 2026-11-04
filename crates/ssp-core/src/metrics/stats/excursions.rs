#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Excursion {
    pub mae: i64,
    pub mfe: i64,
    pub scale: f64,
}

pub fn edge_ratio(trades: &[Excursion]) -> Option<f64> {
    if trades.is_empty() || trades.iter().any(|trade| trade.scale <= 0.0) {
        return None;
    }
    let favourable: f64 = trades
        .iter()
        .map(|trade| trade.mfe as f64 / trade.scale)
        .sum();
    let adverse: f64 = trades
        .iter()
        .map(|trade| trade.mae.unsigned_abs() as f64 / trade.scale)
        .sum();
    (adverse > 0.0).then_some(favourable / adverse)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/excursions.rs"]
mod tests;
