use super::value::Metric;
use crate::results::fills::Fill;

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

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/fill_quality.rs"]
mod tests;
