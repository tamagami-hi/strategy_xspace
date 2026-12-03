use super::*;

#[test]
fn it_keeps_fills_events_gaps_and_the_end_and_a_seek_back_cuts_them_at_its_second() {
    let history = SharedHistory::default();
    let mut sent = Vec::new();
    for (event, data) in [
        ("fill", json!({"ts": 5_000, "leg": 0})),
        ("event", json!({"ts": 9_000, "kind": "entry"})),
        ("gap", json!({"from_ts": 7_000, "to_ts": 8_000})),
        ("state", json!({"ts": 9_000})),
        ("fill", json!({"ts": 12_000, "leg": 1})),
        ("gap", json!({"from_ts": 10_000, "to_ts": 11_000})),
        ("end", json!({"summary": {"trades": 1}})),
    ] {
        sent.push(noted(&history, event, &data));
    }
    assert_eq!(
        sent,
        [Some(1), Some(2), Some(3), None, Some(4), Some(5), Some(6)]
    );
    let whole = kept_of(&history, 3);
    assert_eq!(whole.history["missed"], 3);
    assert_eq!(whole.history["fills"].as_array().unwrap().len(), 2);
    assert_eq!(whole.end, Some(json!({"summary": {"trades": 1}})));
    assert_eq!(whole.sent, 6);
    rewound(&history, 7);
    let cut = kept_of(&history, 0);
    assert_eq!(
        cut.history,
        json!({
            "missed": 0,
            "fills": [{"ts": 5_000, "leg": 0}],
            "events": [],
            "gaps": [{"from_ts": 7_000, "to_ts": 8_000}],
        })
    );
    assert_eq!(cut.end, None);
    assert_eq!(cut.sent, 6);
}
