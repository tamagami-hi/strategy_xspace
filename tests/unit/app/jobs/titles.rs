use super::{named, title};
use crate::http::analyses::RUN_KINDS;
use crate::jobs::market_read::reads_market;
use std::collections::HashSet;

fn first_job(kind: &str) -> &'static str {
    match reads_market(kind) {
        true => "market_read",
        false => "analysis",
    }
}

#[test]
fn every_kind_a_run_may_ask_for_has_a_title_of_its_own() {
    let titles: Vec<&str> = RUN_KINDS
        .iter()
        .map(|kind| title(first_job(kind), kind))
        .collect();
    let distinct: HashSet<&str> = titles.iter().copied().collect();
    assert_eq!(distinct.len(), RUN_KINDS.len(), "{titles:?}");
    assert!(!titles.contains(&"Analysis"), "{titles:?}");
}

#[test]
fn the_step_after_a_market_read_is_named_for_the_charts_it_draws() {
    let read = [
        (
            "attribution",
            "Greek attribution",
            "Charts of the Greek attribution",
        ),
        (
            "smile",
            "Volatility smile",
            "Charts of the volatility smile",
        ),
        ("margin", "Margin", "Charts of the margin"),
    ];
    for (kind, reading, charting) in read {
        assert_eq!(title("market_read", kind), reading);
        assert_eq!(title("analysis", kind), charting);
    }
    assert_eq!(title("analysis", "full"), "Full analysis");
}

#[test]
fn an_unknown_kind_keeps_the_word_analysis() {
    assert_eq!(title("analysis", "noise"), "Analysis");
    assert_eq!(title("market_read", "noise"), "Analysis");
    assert_eq!(named("analysis", "noise", "October"), "Analysis of October");
}

#[test]
fn a_name_is_the_title_of_its_subject() {
    let name = named("analysis", "margin", "NIFTY straddle");
    assert_eq!(name, "Charts of the margin of NIFTY straddle");
}
