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
fn the_first_of_a_list_say_how_many_the_range_and_the_run_hold() {
    let dates: Vec<Value> = (0..7).map(|date| json!(date)).collect();
    let (kept, count) = first(5, &dates, 1700);
    assert_eq!(kept[..], dates[..5]);
    assert_eq!(count, json!({"kept": 5, "in_range": 7, "of": 1700}));
    let (none, count) = first(5, &[], 3);
    assert!(none.is_empty());
    assert_eq!(count, json!({"kept": 0, "in_range": 0, "of": 3}));
}

#[test]
fn a_list_beside_an_answer_gives_five_where_they_fit_the_cap_and_else_none() {
    let beside = |bytes: usize| move |few: usize| json!([few, "x".repeat(bytes)]);
    let room = MOST_BYTES - json!([5, ""]).to_string().len();
    assert_eq!(first_few_that_fit(beside(room))[0], 5);
    assert_eq!(first_few_that_fit(beside(room + 1))[0], 0);
}

#[test]
fn counted_replaces_a_list_or_an_object_by_its_size() {
    assert_eq!(counted(&json!([1, 2, 3])), json!({"count": 3}));
    assert_eq!(counted(&json!({"a": 1})), json!({"count": 1}));
    assert_eq!(counted(&json!([])), json!({"count": 0}));
    assert_eq!(counted(&Value::Null), Value::Null);
}

#[test]
fn a_step_takes_its_rows_from_offset_with_the_total_and_where_the_next_begins() {
    let rows: Vec<Value> = (0..5).map(|row| json!(row)).collect();
    let first = step(&rows, None, 2);
    assert_eq!(first.kept, [json!(0), json!(1)]);
    assert_eq!((first.total, first.next_offset), (5, Some(2)));
    let last = step(&rows, Some(3), 2);
    assert_eq!((last.kept.len(), last.next_offset), (2, None));
    let past = step(&rows, Some(9), 2);
    assert_eq!((past.kept.len(), past.next_offset), (0, None));
}

#[test]
fn only_keeps_the_named_fields_as_they_were_and_a_null_stays_null() {
    let value = json!({"a": null, "b": {"c": 1}, "d": 2});
    assert_eq!(
        only(&value, &["a", "b", "e"]),
        json!({"a": null, "b": {"c": 1}})
    );
    assert_eq!(only(&Value::Null, &["a"]), Value::Null);
}
