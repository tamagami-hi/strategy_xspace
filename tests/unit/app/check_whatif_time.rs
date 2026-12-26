use super::*;
use crate::check_whatif::tests::{COMMIT, Place, remembers_every_day_alike};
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
    let rows = ssp_core::whatif::lock::sha256_hex(&fs::read(place.path("admin.json")).unwrap());
    assert_eq!(report["inputs"]["admin_sha256"], *rows);
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(report["clock"]["days"], 16);
    remembers_every_day_alike(&report);
    assert_eq!(report["files_skipped"], json!({}));
    assert_eq!(
        report["left_out"][0]["dates"],
        json!(["2021-01-01", "2021-01-04", "2025-01-01"])
    );
    assert_eq!(report["left_out"][0]["reason"], "day_not_held");
    assert_eq!(report["first"], "2020-12-30");
    assert_eq!(report["last"], "2025-01-02");
    let left_out = report["left_out"].as_array().unwrap();
    let locked = left_out
        .iter()
        .any(|row| row["first"].as_str().unwrap().starts_with("2024"));
    assert!(!locked, "{left_out:?}");
    let parts = report["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 24);
    for figure in ["back_where_it_was", "over_many_days"] {
        let counts = said["outcomes"][figure].as_object().unwrap().values();
        let counted: u64 = counts.map(|count| count.as_u64().unwrap()).sum();
        assert_eq!(counted, 12, "one outcome a part of the rule in use");
    }
    let second = report["parts_with_drift"].as_array().unwrap();
    let judged = |parts: &[Value]| -> u64 {
        let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
        days.max().unwrap()
    };
    assert_eq!(second.len(), 24);
    assert!(judged(second) > 0);
    assert!(
        judged(second) < judged(parts),
        "the first year has no drift"
    );
    let drifts = report["time_and_drift"].as_array().unwrap();
    assert!(!drifts.is_empty());
    let years: Vec<i64> = drifts
        .iter()
        .map(|row| row["year"].as_i64().unwrap())
        .collect();
    assert!(!years.contains(&2020), "no year stands before the first");
    assert_eq!(said["taken"], report["taken"]);
    let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
    assert!(days.clone().max().unwrap() > 0);
    let text = fs::read_to_string(place.path("time/time.csv")).unwrap();
    let days_of = |rows: &Value, count: &str| -> u64 {
        let rows = rows.as_array().unwrap().iter();
        let rows = rows.filter(|row| row["rule"] != "k");
        rows.map(|row| row[count].as_u64().unwrap()).sum()
    };
    let rows = days_of(&report["parts"], "days")
        + days_of(&report["parts_with_drift"], "days")
        + days_of(&report["still_hours"], "hours");
    assert!(
        rows > 0 && text.lines().count() as u64 == 1 + rows,
        "{text}"
    );
    assert_eq!(place.time("time", 1).0, 1, "it stands already");
    assert_eq!(place.time("three", 3).0, 0);
    for name in place.listed("time") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("time") == read("three"), "{name}");
    }
}

#[test]
fn the_proof_of_time_is_refused_where_a_measuring_is() {
    let place = Place::new();
    let refused = |change: &dyn Fn(&mut crate::cli_whatif::Folders)| {
        let mut args = TimeArgs {
            folders: place.folders("time", 1),
            underlying: ssp_core::whatif::days::Index::Nifty,
        };
        change(&mut args.folders);
        timed(&args, &crate::check_whatif::tests::small()).unwrap_err()
    };
    let gone = refused(&|folders| folders.candles = "/no/such/candles".into());
    assert_eq!(gone, "--candles names no folder: /no/such/candles");
    fs::create_dir(place.path("candles")).unwrap();
    let inside = refused(&|folders| {
        folders.candles = place.path("candles");
        folders.out = folders.candles.join("time");
    });
    assert!(inside.contains("which is only read"), "{inside}");
}

#[test]
fn without_index_hours_no_time_is_proven_and_nothing_is_written() {
    let place = Place::new();
    place.write_admin("2030-01-01");
    assert_eq!(place.time("time", 1).0, 1);
    assert!(!place.path("time").exists());
}
