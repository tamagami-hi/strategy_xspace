use super::days::SeriesDay;
use super::value::{Measured, Metric, Unit, sum};
use crate::costs::units::{NANO, ceil_div};
use crate::results::fills::{COMPONENTS, ChargeComponents};
use std::collections::BTreeMap;

pub type ComponentTotals = BTreeMap<String, Option<i64>>;

pub const LOTS_DIFFER: &str =
    "a position's legs opened different lots, and how many lots such a position counts is open";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostFacts {
    pub fills: usize,
    pub trades: usize,
    pub lots: Option<i64>,
    pub slippage_pct_set: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CostFigures {
    pub net_pnl_per_lot: Metric,
    pub cost_share_of_gross: Metric,
    pub cost_per_trade: Metric,
    pub charges_by_component: Measured<ComponentTotals>,
}

pub fn component_totals(charged: &[Option<&ChargeComponents>]) -> ComponentTotals {
    let nano_of = |place: usize| -> Option<i128> {
        charged.iter().try_fold(0i128, |total, fill| {
            total.checked_add((*fill)?.each()[place]?)
        })
    };
    COMPONENTS
        .iter()
        .enumerate()
        .map(|(place, name)| {
            let paise = nano_of(place).and_then(|nano| i64::try_from(ceil_div(nano, NANO)).ok());
            (name.to_string(), paise)
        })
        .collect()
}

pub fn cost_figures(
    series: &[SeriesDay],
    facts: CostFacts,
    components: ComponentTotals,
) -> CostFigures {
    let lots = facts
        .lots
        .map_or(0, |lots| usize::try_from(lots).unwrap_or(0));
    let total = |value: fn(&SeriesDay) -> Option<i64>| sum(series.iter().map(value));
    let net = total(|day| day.net_pnl).filter(|_| lots > 0);
    let gross = total(|day| day.gross_pnl).filter(|gross| *gross > 0);
    let pct = if facts.slippage_pct_set {
        total(|day| day.pct_slippage)
    } else {
        Some(0)
    };
    let cost = sum([
        total(|day| day.spread_slippage),
        pct,
        total(|day| day.charges),
    ]);
    let per_trade = cost.filter(|_| facts.trades > 0);
    CostFigures {
        net_pnl_per_lot: Metric::real(net.map(|net| net as f64 / lots as f64), lots, Unit::Paise)
            .because(facts.lots.is_none().then(|| LOTS_DIFFER.to_string())),
        cost_share_of_gross: Metric::real(
            cost.zip(gross)
                .map(|(cost, gross)| cost as f64 / gross as f64),
            facts.fills,
            Unit::Ratio,
        ),
        cost_per_trade: Metric::real(
            per_trade.map(|cost| cost as f64 / facts.trades as f64),
            facts.trades,
            Unit::Paise,
        ),
        charges_by_component: Measured::new(Some(components), facts.fills, Unit::Paise),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/cost_figures.rs"]
mod tests;
