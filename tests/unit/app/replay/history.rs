use super::*;

#[test]
fn it_keeps_fills_events_and_gaps_and_a_seek_back_cuts_them_at_its_second() {
    let history = SharedHistory::default();
    noted(&history, "fill", &json!({"ts": 5_000, "leg": 0}));
    noted(&history, "event", &json!({"ts": 9_000, "kind": "entry"}));
    noted(&history, "gap", &json!({"from_ts": 7_000, "to_ts": 8_000}));
    noted(&history, "state", &json!({"ts": 9_000}));
    noted(&history, "fill", &json!({"ts": 12_000, "leg": 1}));
    noted(
        &history,
        "gap",
        &json!({"from_ts": 10_000, "to_ts": 11_000}),
    );
    let whole = history_of(&history, 3);
    assert_eq!(whole["missed"], 3);
    assert_eq!(whole["fills"].as_array().unwrap().len(), 2);
    assert_eq!(whole["events"].as_array().unwrap().len(), 1);
    rewound(&history, 7);
    assert_eq!(
        history_of(&history, 0),
        json!({
            "missed": 0,
            "fills": [{"ts": 5_000, "leg": 0}],
            "events": [],
            "gaps": [{"from_ts": 7_000, "to_ts": 8_000}],
        })
    );
}
