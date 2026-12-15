use super::*;
use serde_json::{Value, json};
use ssp_core::spec::validate::validate;
use std::path::Path;
use time::macros::{date, datetime};

const SHARED_DAY: Date = date!(2026 - 09 - 01);
const LATE: u64 = datetime!(2026-09-01 15:29:00 +05:30).unix_timestamp() as u64;

fn reading(expressions: &[&str]) -> Document {
    let example = include_str!("../../../fixtures/examples/example_b.json");
    let mut spec: Value = serde_json::from_str(example).unwrap();
    let exits = expressions.iter();
    let exits: Vec<Value> = exits
        .map(|expr| json!({"expr": expr, "exit": "all"}))
        .collect();
    spec["exit_conditions"] = Value::Array(exits);
    let checked = validate(&spec.to_string());
    let document = checked
        .document
        .unwrap_or_else(|| panic!("{:?}", checked.issues));
    resolve(&document, &defaults(&document.parameters)).unwrap()
}

fn named(expressions: &[&str]) -> Vec<(String, Option<i64>)> {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let sources = Sources {
        archive,
        registry: PathBuf::new(),
    };
    let registry = Registry::default();
    let opening = Opening {
        sources: &sources,
        cache: None,
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: SHARED_DAY,
        registry: &registry,
    };
    let days = named_vix_of(&opening, &reading(expressions)).unwrap();
    let read = |(name, day): (String, VixDay)| {
        let value = day.at_or_before(LATE);
        (name, value)
    };
    days.into_iter().map(read).collect()
}

#[test]
fn an_index_named_for_its_vix_opens_that_index_s_day() {
    let found = named(&["vix(\"BANKNIFTY\") > 0"]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "BANKNIFTY");
    assert!(found[0].1.is_some(), "{found:?}");
}

#[test]
fn vix_itself_needs_no_second_day() {
    assert_eq!(named(&["vix > 0", "vix(\"NIFTY\") > 0"]), []);
}

#[test]
fn an_index_the_archive_lacks_reads_unknown_and_never_another_s_vix() {
    assert_eq!(
        named(&["vix(\"FINNIFTY\") > 0"]),
        [("FINNIFTY".to_string(), None)]
    );
}
