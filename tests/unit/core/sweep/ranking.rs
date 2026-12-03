use super::*;
use crate::metrics::objective::{COUNTS_TRADES, OBJECTIVES};
use serde_json::json;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/ranking/family.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn metrics_of(trial: &Value, objective: &str) -> Value {
    let never = trial["never_traded"].as_bool() == Some(true);
    let unit = match trial["positions"].as_bool() == Some(true) {
        true => "positions",
        false => "legs",
    };
    let mut metrics = json!({
        "days_traded": { "value": if never { 0 } else { 3 } },
        "net_pnl": { "value": if never { json!(0) } else { json!(12_500) } },
        "trades_counted": unit,
    });
    metrics[objective] = json!({ "value": trial["value"] });
    metrics
}

#[test]
fn every_golden_family_ranks_as_the_worker_ranks_it() {
    for case in golden()["cases"].as_array().unwrap() {
        let objective = case["objective"].as_str().unwrap();
        let trials = case["trials"].as_array().unwrap();
        let candidates: Vec<Candidate> = trials
            .iter()
            .map(|trial| {
                let metrics = metrics_of(trial, objective);
                Candidate::of(trial["index"].as_i64().unwrap(), Some(&metrics), objective)
            })
            .collect();
        let order: Vec<i64> = ranked(objective, &candidates)
            .into_iter()
            .map(|at| candidates[at].index)
            .collect();
        let expected: Vec<i64> = serde_json::from_value(case["ranked"].clone()).unwrap();
        assert_eq!(order, expected, "{}", case["name"]);
    }
}

#[test]
fn the_golden_s_lists_are_the_engine_s() {
    let golden = golden();
    let listed =
        |key: &str| -> Vec<String> { serde_json::from_value(golden[key].clone()).unwrap() };
    assert_eq!(listed("counts_trades"), COUNTS_TRADES.map(String::from));
    assert_eq!(
        listed("zero_when_never_traded"),
        ZERO_WHEN_NEVER_TRADED.map(String::from)
    );
    let minimised: Vec<String> = OBJECTIVES
        .iter()
        .filter(|(_, direction)| *direction == Direction::Minimise)
        .map(|(name, _)| name.to_string())
        .collect();
    assert_eq!(listed("minimised"), minimised);
}

#[test]
fn a_trial_with_an_unknown_day_is_never_scored_at_zero() {
    let unknown = json!({ "days_traded": { "value": 0 }, "net_pnl": { "value": null } });
    assert_eq!(score_of(&unknown, "sharpe"), None);
    let flat = json!({ "days_traded": { "value": 0 }, "net_pnl": { "value": 0 } });
    assert_eq!(score_of(&flat, "sharpe_lo"), Some(0.0));
    assert_eq!(score_of(&flat, "sortino"), None);
}
