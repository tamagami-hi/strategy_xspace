use super::value::Metric;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::sim::quote::TOUCH_CROSSED;
use std::collections::BTreeSet;
use time::Date;

pub fn past_displayed(fills: &[&Fill]) -> Metric {
    let shown: Vec<&&Fill> = fills
        .iter()
        .filter(|fill| fill.displayed_qty.is_some())
        .collect();
    let past = shown
        .iter()
        .filter(|fill| fill.exceeded_displayed_qty)
        .count();
    Metric::ratio(past, shown.len())
}

pub fn crossed_touches(events: &[Event], kept: &BTreeSet<Date>) -> u64 {
    events
        .iter()
        .filter(|event| event.kind == TOUCH_CROSSED && kept.contains(&event.date))
        .count() as u64
}

pub fn crossed_label(orders: u64) -> Option<String> {
    let said = "met a crossed touch (ask under bid) and waited for a sound one";
    match orders {
        0 => None,
        1 => Some(format!("1 order {said}")),
        many => Some(format!("{many} orders {said}")),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/fill_quality.rs"]
mod tests;
