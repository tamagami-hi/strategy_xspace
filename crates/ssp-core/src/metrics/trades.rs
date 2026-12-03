use super::value::{Metric, Unit, Value, nano_to_paise};
use crate::results::positions::Position;
use crate::results::view::ViewTrade;

#[derive(Debug, Clone, PartialEq)]
pub struct TradeMetrics {
    pub trades: Metric,
    pub win_rate: Metric,
    pub avg_win: Metric,
    pub avg_loss: Metric,
}

pub fn trade_metrics(trades: &[ViewTrade]) -> TradeMetrics {
    net_metrics(trades.iter().map(|view| view.trade.net_pnl).collect())
}

pub fn position_metrics(positions: &[Position]) -> TradeMetrics {
    net_metrics(positions.iter().map(|position| position.net_pnl).collect())
}

pub fn net_metrics(nets: Vec<Option<i128>>) -> TradeMetrics {
    let count = nets.len();
    let nets: Option<Vec<i128>> = nets.into_iter().collect();
    let Some(nets) = nets else {
        return TradeMetrics {
            trades: Metric::count(count, count),
            win_rate: Metric::new(None, count, Unit::Ratio),
            avg_win: Metric::new(None, 0, Unit::Paise),
            avg_loss: Metric::new(None, 0, Unit::Paise),
        };
    };
    let wins: Vec<i128> = nets.iter().copied().filter(|net| *net > 0).collect();
    let losses: Vec<i128> = nets.iter().copied().filter(|net| *net < 0).collect();
    TradeMetrics {
        trades: Metric::count(count, count),
        win_rate: Metric::ratio(wins.len(), count),
        avg_win: mean(&wins),
        avg_loss: mean(&losses),
    }
}

fn mean(nets: &[i128]) -> Metric {
    let total: i128 = nets.iter().sum();
    let value = (!nets.is_empty()).then(|| Value::Real(nano_to_paise(total) / nets.len() as f64));
    Metric::new(value, nets.len(), Unit::Paise)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/trades.rs"]
mod tests;
