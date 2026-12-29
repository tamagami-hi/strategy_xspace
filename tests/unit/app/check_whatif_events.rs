use super::*;
use serde_json::json;
use std::fs;
use time::macros::date;

fn read(text: &str) -> Result<GivenEvents, String> {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("events.json");
    fs::write(&file, text).unwrap();
    read_events(&file, Index::Nifty)
}

fn row(date: &str, kind: &str, underlying: Option<&str>, words: &str) -> Value {
    json!({"id": 3, "date": date, "kind": kind, "underlying": underlying, "description": words})
}

#[test]
fn a_list_and_a_table_give_the_same_events_and_tell_what_they_hold() {
    let rows = [
        row("2021-02-01", "budget", None, "speech at 11:00"),
        row("2021-02-05", "policy", Some("NIFTY"), "statement at 10:00"),
        row(
            "2021-02-08",
            "policy",
            Some("BANKNIFTY"),
            "statement at 10:00",
        ),
        row("2021-02-09", "results", None, "a company at 14:00"),
        row("2021-05-02", "election", None, "five states"),
    ];
    let alone = read(&json!(rows).to_string()).unwrap();
    let held = read(&json!({"market_events": rows, "holidays": []}).to_string()).unwrap();
    assert_eq!(alone.planned, held.planned);
    let entered = [
        (date!(2021 - 02 - 01), "budget", "speech at 11:00"),
        (date!(2021 - 02 - 05), "policy", "statement at 10:00"),
        (date!(2021 - 05 - 02), "election", "five states"),
    ];
    let entered = entered.map(|(date, kind, words)| Entered::of(date, kind, words).unwrap());
    assert_eq!(alone.planned, Planned::of(&entered));
    let told = &alone.told;
    let counts = ["rows", "known_kinds", "with_an_hour"].map(|name| told[name].as_u64());
    assert_eq!(counts, [Some(5), Some(3), Some(2)]);
    assert_eq!(told["sha256"].as_str().unwrap().len(), 64);
    assert_ne!(told["sha256"], held.told["sha256"]);
}

#[test]
fn a_file_that_is_none_and_a_date_that_is_none_are_refused_by_name() {
    let bad = json!([row("2021-2-1", "budget", None, "speech at 11:00")]);
    for text in ["{}", "nothing", &bad.to_string()] {
        let why = read(text).unwrap_err();
        assert!(why.contains("events.json is no file of events"), "{why}");
    }
    let gone = read_events(Path::new("/nowhere/events.json"), Index::Nifty);
    assert!(gone.unwrap_err().contains("events.json"));
}
