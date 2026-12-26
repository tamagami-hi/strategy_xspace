use super::*;
use crate::check_whatif::tests::{COMMIT, Place, passing, ran, small};
use crate::cli_whatif::WhatIfArgs;
use std::fs;

fn asked(place: &Place, out: &str, threads: usize) -> PeakArgs {
    PeakArgs {
        folders: place.folders(out, threads),
        rule: place.path("chosen/rule.json"),
    }
}

#[test]
fn the_check_after_fast_moves_reads_the_free_days_with_the_rule_s_dials_and_writes_its_two_files() {
    let place = Place::new();
    passing(&place);
    let (code, said) = ran(&WhatIfArgs::Peak(asked(&place, "peak", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("peak"), ["peak.csv", "peak.json"]);
    let report = place.json("peak/peak.json");
    assert_eq!(
        (&report["commit"], &report["underlying"]),
        (&json!(COMMIT), &json!("NIFTY"))
    );
    assert_eq!(report["marks_sha256"], Limits::PLAN.sha256());
    let rule = fs::read(place.path("chosen/rule.json")).unwrap();
    let sealed = ssp_core::whatif::lock::sha256_hex(&rule);
    assert_eq!(report["rule"]["sha256"], *sealed);
    assert_eq!(report["days"], said["days"]);
    let dates = [&report["first"], &report["last"]];
    assert_eq!(dates, [&json!("2021-01-06"), &json!("2025-01-02")]);
    let reasons: Vec<&Value> = report["left_out"].as_array().unwrap().iter().collect();
    let no_rule = reasons.iter().find(|row| row["reason"] == NO_RULE).unwrap();
    assert_eq!(no_rule["dates"], json!(["2020-12-30", "2020-12-31"]));
    let year = |row: &&&Value| row["first"].as_str().unwrap().starts_with("2024");
    assert!(
        !reasons.iter().any(|row| year(&row)),
        "no locked day is named"
    );
    let fast = &report["fast_days"];
    assert_eq!(
        (&fast["fall"]["read"], &fast["rise"]["read"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(
        report["sides"],
        json!({"fall": "too_few_days", "rise": "too_few_days"})
    );
    for told in ["fast_days", "sides", "side_by_side"] {
        assert_eq!(said[told], report[told], "{told}");
    }
    let text = fs::read_to_string(place.path("peak/peak.csv")).unwrap();
    assert!(text.lines().count() > 3, "{text}");
    assert_eq!(ran(&WhatIfArgs::Peak(asked(&place, "three", 3))).0, 0);
    for name in place.listed("peak") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("peak") == read("three"), "{name}");
    }
}

#[test]
fn a_file_that_is_no_chosen_rule_or_one_that_failed_is_refused_before_a_day_is_read() {
    let place = Place::new();
    let refused = || peaked(&asked(&place, "peak", 1), &small()).unwrap_err();
    let none = refused();
    assert!(none.contains("rule.json: no rule"), "{none}");
    assert_eq!(place.measure("chosen", 1, true).0, 0);
    let failed = refused();
    assert!(
        failed.contains("it failed a mark on the free days"),
        "{failed}"
    );
    assert!(!place.path("peak").exists());
}
