use super::*;

#[test]
fn columns_keep_first_seen_order_and_null_a_missing_key() {
    let rows = vec![
        json!({"a": 1, "b": {"x": [1, 2]}}),
        json!({"b": 2, "c": "z"}),
    ];
    assert_eq!(
        columns(&rows),
        json!({"columns": ["a", "b", "c"], "rows": [[1, {"x": [1, 2]}, null], [null, 2, "z"]]})
    );
    assert_eq!(columns(&[]), json!({"columns": [], "rows": []}));
}

#[test]
fn between_keeps_the_dated_entries_in_the_range_and_counts_them() {
    let days = vec![
        json!({"date": "2026-01-01"}),
        json!({"date": "2026-01-05"}),
        json!("2026-01-09"),
        json!({"other": 1}),
    ];
    let (kept, count) = between(&days, "2026-01-02", "2026-01-09");
    assert_eq!(
        kept,
        vec![json!({"date": "2026-01-05"}), json!("2026-01-09")]
    );
    assert_eq!(count, json!({"kept": 2, "of": 4}));
    let (none, count) = between(&days, "2027-01-01", "2027-02-01");
    assert!(none.is_empty());
    assert_eq!(count, json!({"kept": 0, "of": 4}));
    let expiries = json!({"2026-01-01": "2026-01-01", "2026-01-05": "2026-01-08"});
    let (kept, count) = between_keys(expiries.as_object().unwrap(), "2026-01-02", "2026-01-31");
    assert_eq!(kept, json!({"2026-01-05": "2026-01-08"}));
    assert_eq!(count, json!({"kept": 1, "of": 2}));
}

#[test]
fn counted_replaces_a_list_or_an_object_by_its_size() {
    assert_eq!(counted(&json!([1, 2, 3])), json!({"count": 3}));
    assert_eq!(counted(&json!({"a": 1})), json!({"count": 1}));
    assert_eq!(counted(&json!([])), json!({"count": 0}));
    assert_eq!(counted(&Value::Null), Value::Null);
}
