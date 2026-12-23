use super::*;
use axum::http::StatusCode;

const ANALYSIS: &str = "0190a0a0-0000-7000-8000-000000000001";

fn rows(count: usize) -> Value {
    Value::Array((0..count).map(|index| json!({"day": index})).collect())
}

fn table(count: usize) -> Answer {
    Answer {
        status: StatusCode::OK,
        body: json!({"name": "days", "rows": rows(count)}),
    }
}

#[test]
fn a_table_gives_its_rows_from_offset_with_the_total_and_the_next_offset() {
    let asked = json!({"analysis_id": ANALYSIS, "name": "days", "offset": 2, "limit": 3});
    let cut = table_cut(table(7), &asked).unwrap();
    assert_eq!(cut["total"], 7);
    assert_eq!(cut["next_offset"], 5);
    assert_eq!(cut["rows"]["rows"], json!([[2], [3], [4]]));
    let last = json!({"analysis_id": ANALYSIS, "name": "days", "offset": 5, "limit": 3});
    let cut = table_cut(table(7), &last).unwrap();
    assert!(cut["next_offset"].is_null());
    assert_eq!(cut["rows"]["rows"], json!([[5], [6]]));
    let past = json!({"analysis_id": ANALYSIS, "name": "days", "offset": 9});
    let cut = table_cut(table(7), &past).unwrap();
    assert_eq!(cut["rows"]["rows"], json!([]));
    assert!(cut["next_offset"].is_null());
}

#[test]
fn a_tables_name_is_one_path_part_and_its_limit_has_a_most() {
    for name in ["../report", "days?format=arrow", "a/b", ""] {
        let refused = table_ask(json!({"analysis_id": ANALYSIS, "name": name})).unwrap_err();
        assert_eq!(refused.code(), "bad_arguments", "{name}");
    }
    assert!(table_ask(json!({"analysis_id": ANALYSIS, "name": "days", "limit": 201})).is_err());
    assert!(table_ask(json!({"analysis_id": ANALYSIS, "name": "regime_days"})).is_ok());
}

#[test]
fn jobs_take_only_the_three_orders() {
    assert!(jobs_ask(json!({"order": "newest"})).is_ok());
    let refused = jobs_ask(json!({"order": "biggest"})).unwrap_err();
    assert!(
        refused.body()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("oldest")
    );
    assert!(jobs_ask(json!({"limit": 51})).is_err());
}
