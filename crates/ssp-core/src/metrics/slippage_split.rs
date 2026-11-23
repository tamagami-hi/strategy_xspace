use super::slippage::SlippageInput;
use super::value::{Metric, Unit, Value, sum};
use crate::results::fills::{Fill, Side};
use crate::results::view::ViewTrade;
use crate::sim::order::spread_slippage as against;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillParts {
    pub spread: Option<i64>,
    pub delay: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parts {
    pub spread: Metric,
    pub delay: Metric,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Split {
    pub total: Parts,
    pub per_trade: Parts,
    pub per_fill: Parts,
    pub entries: Parts,
    pub exits: Parts,
}

const UNKNOWN: FillParts = FillParts {
    spread: None,
    delay: None,
};

const NOTHING_TRADED: FillParts = FillParts {
    spread: Some(0),
    delay: Some(0),
};

pub fn decision_touch(fill: &Fill) -> Option<i64> {
    match fill.side {
        Side::Buy => fill.decision.ask,
        Side::Sell => fill.decision.bid,
    }
}

pub fn fill_parts(fill: &Fill) -> FillParts {
    if fill.is_settlement() {
        return NOTHING_TRADED;
    }
    let touch = decision_touch(fill);
    FillParts {
        spread: touch.and_then(|touch| against(fill.side, touch, fill.decision.ltp, fill.quantity)),
        delay: against(fill.side, fill.fill_price, touch, fill.quantity),
    }
}

fn plus(one: FillParts, other: FillParts) -> FillParts {
    FillParts {
        spread: sum([one.spread, other.spread]),
        delay: sum([one.delay, other.delay]),
    }
}

pub fn summed(fills: &[&Fill]) -> FillParts {
    let parts: Vec<FillParts> = fills.iter().map(|fill| fill_parts(fill)).collect();
    FillParts {
        spread: sum(parts.iter().map(|part| part.spread)),
        delay: sum(parts.iter().map(|part| part.delay)),
    }
}

pub fn mean(values: &[i64]) -> Metric {
    let total: i128 = values.iter().map(|value| i128::from(*value)).sum();
    let value = (!values.is_empty()).then(|| Value::Real(total as f64 / values.len() as f64));
    Metric::new(value, values.len(), Unit::Paise)
}

fn totals(fills: &[&Fill]) -> Parts {
    let summed = summed(fills);
    Parts {
        spread: Metric::paise(summed.spread, fills.len()),
        delay: Metric::paise(summed.delay, fills.len()),
    }
}

fn means(parts: &[FillParts]) -> Parts {
    let spreads: Vec<i64> = parts.iter().filter_map(|part| part.spread).collect();
    let delays: Vec<i64> = parts.iter().filter_map(|part| part.delay).collect();
    Parts {
        spread: mean(&spreads),
        delay: mean(&delays),
    }
}

fn trade_parts(viewed: &ViewTrade, by_id: &BTreeMap<u32, &Fill>) -> FillParts {
    let of = |id: Option<u32>| {
        id.and_then(|id| by_id.get(&id))
            .map_or(UNKNOWN, |fill| fill_parts(fill))
    };
    let trade = &viewed.trade;
    plus(of(Some(trade.entry_fill_id)), of(trade.exit_fill_id))
}

pub fn split(
    input: &SlippageInput<'_>,
    fills: &[&Fill],
    entries: &[&Fill],
    exits: &[&Fill],
) -> Split {
    let by_id: BTreeMap<u32, &Fill> = input
        .fills
        .iter()
        .map(|fill| (fill.fill_id, fill))
        .collect();
    let per_trade: Vec<FillParts> = input
        .trades
        .iter()
        .map(|viewed| trade_parts(viewed, &by_id))
        .collect();
    let per_fill: Vec<FillParts> = fills.iter().map(|fill| fill_parts(fill)).collect();
    Split {
        total: totals(fills),
        per_trade: means(&per_trade),
        per_fill: means(&per_fill),
        entries: totals(entries),
        exits: totals(exits),
    }
}

pub fn touchless_label(fills: &[&Fill]) -> Option<String> {
    let touchless = fills
        .iter()
        .filter(|fill| decision_touch(fill).is_none())
        .count();
    match touchless {
        0 => None,
        1 => Some(
            "1 fill with no touch at its decision second, so its spread and delay are unknown"
                .to_string(),
        ),
        many => Some(format!(
            "{many} fills with no touch at their decision second, so their spread and delay are unknown"
        )),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/slippage_split.rs"]
mod tests;
