use crate::jobs::analysis::FULL;
use crate::jobs::kind::Kind;
use crate::jobs::market_read::{ATTRIBUTION, MARGIN, SMILE};

const UNTITLED: &str = "Analysis";

const TITLES: [(&str, &str); 7] = [
    (FULL, "Full analysis"),
    ("validation", "Validation"),
    ("monte_carlo", "Monte Carlo"),
    ("regimes", "Regimes"),
    (ATTRIBUTION, "Greek attribution"),
    (SMILE, "Volatility smile"),
    (MARGIN, "Margin"),
];

const CHARTS: [(&str, &str); 3] = [
    (ATTRIBUTION, "Charts of the Greek attribution"),
    (SMILE, "Charts of the volatility smile"),
    (MARGIN, "Charts of the margin"),
];

fn found(table: &[(&str, &'static str)], kind: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(each, _)| *each == kind)
        .map(|(_, title)| *title)
}

pub fn title(job_kind: &str, analysis_kind: &str) -> &'static str {
    let charts = match job_kind == Kind::Analysis.name() {
        true => found(&CHARTS, analysis_kind),
        false => None,
    };
    charts
        .or_else(|| found(&TITLES, analysis_kind))
        .unwrap_or(UNTITLED)
}

pub fn named(job_kind: &str, analysis_kind: &str, subject: &str) -> String {
    format!("{} of {subject}", title(job_kind, analysis_kind))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/titles.rs"]
mod tests;
