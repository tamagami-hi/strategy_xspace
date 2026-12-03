use super::as_a_run::ended_as_its_run;
use super::day_end::{made, plain};
use crate::limits::support::ready;
use serde_json::{Value, json};

const DAY: &str = "2026-10-26";

fn leg(spec: &Value, id: &str, side: &str) -> Value {
    let mut leg = spec["legs"][0].clone();
    leg["id"] = json!(id);
    leg["instrument"]["side"] = json!(side);
    leg["reentry"] = Value::Null;
    leg["risk"]["stop_loss"] = Value::Null;
    leg
}

fn per_side(spec: &mut Value) {
    spec["legs"] = json!([leg(spec, "pe_short", "PE"), leg(spec, "ce_short", "CE")]);
    spec["parameters"] = json!({});
    spec["overall_risk"] = Value::Null;
    spec["filters"]["dte"] = Value::Null;
    spec["timing"] = json!({
        "entry": { "between": ["09:20:00", "15:00:00"] },
        "exit_time": "15:15:00",
        "no_reentry_after": null
    });
    spec["entry"] = json!({
        "type": "condition_sides",
        "max_entries": 2,
        "books": "per_side",
        "sides": [
            {
                "expr": "time >= 09:20:00", "open": ["pe_short"], "max_entries": 1,
                "exit_conditions": [{ "expr": "time >= 09:45:00", "exit": "all" }]
            },
            { "expr": "time >= 09:45:00", "open": ["ce_short"], "max_entries": 1 }
        ]
    });
}

#[tokio::test]
async fn a_per_side_day_ends_with_one_count_of_its_positions_in_the_summary_and_as_traded() {
    let ready = ready().await;
    let strategy = made(&ready, per_side).await;
    let ended = ended_as_its_run(&ready, strategy, DAY, &plain()).await;
    let end = &ended.end;
    assert_eq!(ended.fills.len(), 4, "{end}");
    assert_eq!(end["summary"]["trades"]["value"], json!(2), "{end}");
    assert_eq!(end["summary"]["legs"]["value"], json!(2), "{end}");
    assert_eq!(
        end["traded"]["trades"], end["summary"]["trades"]["value"],
        "{end}"
    );
    ready.work.app.stop().await;
}
