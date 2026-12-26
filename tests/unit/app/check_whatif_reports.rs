use super::tests::{COMMIT, Place, admin, passing, ran};
use super::*;
use crate::cli_whatif::ExamArgs;
use ssp_core::whatif::lock::Question;
use std::fs;

#[test]
fn every_file_says_which_build_and_which_admin_rows_made_it() {
    let place = Place::new();
    passing(&place);
    let rows = ssp_core::whatif::lock::sha256_hex(&fs::read(place.path("admin.json")).unwrap());
    assert_eq!(place.spreads("spreads", 1).0, 0);
    assert_eq!(ran(&WhatIfArgs::Exam(place.asks(Question::Rule2024))).0, 0);
    for file in [
        "chosen/measure.json",
        "spreads/spreads.json",
        "exam/exam.json",
    ] {
        let report = place.json(file);
        assert_eq!(report["version"], env!("CARGO_PKG_VERSION"), "{file}");
        assert_eq!(report["inputs"]["admin_sha256"], *rows, "{file}");
        assert_eq!(report["clock"]["days"], 16, "{file}");
        assert_eq!(report["clock"]["missed"], json!({}), "{file}");
        assert_eq!(report["files_skipped"], json!({}), "{file}");
    }
    let rule = &place.json("chosen/rule.json")["rule"];
    assert_eq!(rule["code_version"], env!("CARGO_PKG_VERSION"));
    let measured = place.json("chosen/measure.json");
    assert_eq!(rule["inputs"], measured["inputs"]);
    assert_eq!(
        place.json("exam/exam.json")["admin_rows_are_the_rule_s"],
        true
    );
    let mut dearer = admin("2010-01-01");
    dearer["risk_free_rates"][0]["rate_ppb"] = json!(90_000_000);
    fs::write(place.path("admin.json"), dearer.to_string()).unwrap();
    assert_eq!(place.measure("dearer", 1, false).0, 0);
    let dearer = place.json("dearer/measure.json");
    assert_ne!(dearer["errors"], measured["errors"]);
    assert_ne!(dearer["inputs"], measured["inputs"]);
    assert_eq!(dearer["inputs"]["sha256"], measured["inputs"]["sha256"]);
    let (_, said) = ran(&WhatIfArgs::Exam(ExamArgs {
        openings: None,
        open: false,
        ..place.asks(Question::Rule2024)
    }));
    assert_eq!(said["admin_rows_are_the_rule_s"], false);
}

#[test]
fn the_spreads_of_the_archive_s_days_are_written_with_what_was_left_out() {
    let place = Place::new();
    let (code, said) = place.spreads("spreads", 1);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("spreads"), ["spreads.csv", "spreads.json"]);
    let report = place.json("spreads/spreads.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["days"]["made"]["days"], 7);
    assert_eq!(report["days"]["made"]["days_with_0_or_1_left"], 3);
    assert_eq!(report["days"]["checked"]["days"], 0);
    assert_eq!(
        report["left_out"],
        json!([{"reason": "day_not_held", "days": 1, "dates": ["2026-10-27"],
                "first": "2026-10-27", "last": "2026-10-27"}])
    );
    assert_eq!(report["clock"]["days"], 16);
    assert_eq!(
        report["inputs"]["files"], 43,
        "the clock's index and VIX days, and seven days of quotes"
    );
    let made = &report["days"]["made"];
    assert_eq!((&made["minutes"], &made["quotes"]), (&json!(3), &json!(66)));
    assert_eq!(made["uncounted"], json!({"minute_no_index": 17}));
    let cells = report["cells"].as_array().unwrap();
    assert!(!cells.is_empty());
    let text = fs::read_to_string(place.path("spreads/spreads.csv")).unwrap();
    assert_eq!(text.lines().count(), cells.len() + 1);
    assert_eq!(
        (&said["days"], &said["cells"]),
        (&json!(7), &json!(cells.len()))
    );
    assert_eq!(place.spreads("three", 3).0, 0);
    for name in place.listed("spreads") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("spreads") == read("three"), "{name}");
    }
    assert_eq!(place.spreads("spreads", 1).0, 1, "it stands already");
}

#[test]
fn a_measuring_shows_both_versions_of_the_dials_and_says_which_is_kept_and_on_which_clock() {
    let place = Place::new();
    let measured = |out: &str, clock_all_alike, dials_remember| {
        let args = MeasureArgs {
            folders: place.folders(out, 3),
            underlying: Index::Nifty,
            choose: false,
            clock_all_alike,
            dials_remember,
            bent: None,
            finer: clock_all_alike,
            follow: false,
        };
        let (code, said) = ran(&WhatIfArgs::Measure(args));
        assert_eq!(code, 0, "{said}");
        (said, place.json(&format!("{out}/measure.json")))
    };
    let (said, plain) = measured("plain", false, false);
    let (_, remembering) = measured("remembering", false, true);
    let names = ["every_day_alike", "each_year_s_memory"];
    assert_eq!(
        (&plain["dials_of"], &plain["beside"]["dials_of"]),
        (&json!(names[0]), &json!(names[1]))
    );
    assert_eq!(
        (&said["dials_of"], &said["beside"]["dials_of"]),
        (&json!(names[0]), &json!(names[1]))
    );
    for part in ["choice", "marks", "errors", "dials", "numbers"] {
        assert!(!plain[part].is_null());
        assert_eq!(plain[part], remembering["beside"][part], "{part}");
        assert_eq!(plain["beside"][part], remembering[part], "{part}");
    }
    assert_eq!(plain["dials_memory"], remembering["dials_memory"]);
    let memory = &plain["dials_memory"];
    let first = &memory["each_year"][0];
    assert_eq!(
        (&first["year"], &first["form"]),
        (&json!(2021), &json!("a_one"))
    );
    assert_eq!(
        (&first["memory"], &first["days_scored"]),
        (&json!("all_alike"), &json!(0))
    );
    let gained = &memory["against_every_day_alike"][0];
    assert_eq!(
        (&gained["year"], &gained["days"]),
        (&Value::Null, &json!(3))
    );
    let shown = &memory["shown"][0];
    for made in ["made_each_year", "made_each_month"] {
        assert_eq!(shown[made].as_object().unwrap().len(), 6);
    }
    let read = |name: &str| fs::read(place.path(name)).unwrap();
    assert!(read("plain/days.csv") == read("remembering/days_beside.csv"));
    assert_eq!(plain["clock_kept_all_alike"], false);
    let (_, old_clock) = measured("old_clock", true, false);
    assert_eq!(old_clock["clock_kept_all_alike"], true);
    assert_eq!(old_clock["the_drift_in_steps_of"], 0.01);
    assert_eq!(plain.get("the_drift_in_steps_of"), None);
    let years = old_clock["clock"]["memory"].as_array().unwrap();
    assert!(
        years
            .iter()
            .all(|year| year["memory"] == "all_alike" && year["days_scored"] == 0)
    );
}
