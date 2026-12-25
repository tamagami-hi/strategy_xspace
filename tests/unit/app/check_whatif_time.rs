use super::*;
use crate::check_whatif::tests::{COMMIT, Place};
use std::fs;

#[test]
fn the_proof_of_time_reads_the_free_days_with_0_or_1_left_and_opens_no_lock() {
    let place = Place::new();
    let (code, said) = place.time("time", 1);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("time"), ["time.csv", "time.json"]);
    let report = place.json("time/time.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["days"], json!({"0": 3, "1": 2}));
    assert_eq!(
        (&said["days"], &said["rule_used"]),
        (&json!(5), &report["rule_used"])
    );
    assert_eq!(report["first"], "2020-12-30");
    assert_eq!(report["last"], "2025-01-02");
    let left_out = report["left_out"].as_array().unwrap();
    let locked = left_out
        .iter()
        .any(|row| row["first"].as_str().unwrap().starts_with("2024"));
    assert!(!locked, "{left_out:?}");
    let parts = report["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 32);
    let counted: u64 = said["outcomes"]
        .as_object()
        .unwrap()
        .values()
        .map(|n| n.as_u64().unwrap())
        .sum();
    assert_eq!(counted, 16, "one outcome a part of the rule in use");
    let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
    assert!(days.clone().max().unwrap() > 0);
    let text = fs::read_to_string(place.path("time/time.csv")).unwrap();
    assert!(text.lines().count() > 5);
    assert_eq!(place.time("time", 1).0, 1, "it stands already");
    assert_eq!(place.time("three", 3).0, 0);
    for name in place.listed("time") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("time") == read("three"), "{name}");
    }
}

#[test]
fn without_index_hours_no_time_is_proven_and_nothing_is_written() {
    let place = Place::new();
    place.write_admin("2030-01-01");
    assert_eq!(place.time("time", 1).0, 1);
    assert!(!place.path("time").exists());
}
