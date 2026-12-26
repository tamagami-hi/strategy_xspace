use super::BESIDE;
use crate::check::REFUSED;
use crate::check_whatif::tests::{Place, passing, ran};
use crate::cli_whatif::{BentArgs, MeasureArgs, WhatIfArgs};
use serde_json::{Value, json};
use ssp_core::whatif::days::Index;
use std::fs;

const PLACES: [f64; 12] = [
    -4.0, -3.0, -2.0, -1.5, -1.0, -0.5, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0,
];
const GAIN: [f64; 12] = [
    0.08, 0.08, 0.05, 0.04, 0.02, 0.01, 0.01, 0.02, 0.04, 0.05, 0.04, 0.03,
];
const LEVEL: [f64; 12] = [
    0.8, 0.5, 0.2, 0.12, 0.06, 0.02, 0.02, 0.05, 0.11, 0.2, 0.5, 0.8,
];

pub(crate) fn report(place: &Place) {
    let years = [2021, 2022, 2023, 2024, 2025, 2026, 2027];
    let years = years.map(|year| {
        let usual = json!({"places": PLACES, "gain": GAIN, "level": [LEVEL, LEVEL]});
        json!({"year": year, "number": 0.4, "usual": usual})
    });
    let report = json!({"asked": {"answer": "not_known"}, "by_the_mean": years});
    fs::write(place.path("bend.json"), report.to_string()).unwrap();
}

fn bent(place: &Place, out: &str, rule: &str) -> (u8, Value) {
    ran(&WhatIfArgs::Measure(MeasureArgs {
        folders: place.folders(out, 1),
        underlying: Index::Nifty,
        choose: true,
        clock_all_alike: false,
        dials_remember: false,
        bent: Some(BentArgs {
            bends: place.path("bend.json"),
            rule: place.path(rule),
        }),
        finer: false,
    }))
}

#[test]
fn a_rule_that_bends_keeps_the_form_of_today_s_and_says_whose_number_it_took() {
    let place = Place::new();
    passing(&place);
    report(&place);
    let (_, said) = bent(&place, "bent", "chosen/rule.json");
    let (today, report) = (
        place.json("chosen/measure.json"),
        place.json("bent/measure.json"),
    );
    let rule = place.json("chosen/rule.json");
    let form = &rule["rule"]["form"];
    assert_eq!(report["form"], today["form"], "{said}");
    let of = |name: &str| {
        let bytes = fs::read(place.path(name)).unwrap();
        ssp_core::whatif::lock::sha256_hex(&bytes)
    };
    assert_eq!(report["bends_sha256"], *of("bend.json"));
    assert_eq!(report["form_of_the_rule"], *of("chosen/rule.json"));
    assert_eq!(today.get("bends_sha256"), None);
    let beside = &report[BESIDE];
    assert_eq!(
        (&said[BESIDE], today.get(BESIDE)),
        (&beside["answer"], None)
    );
    assert!(beside["days"].as_u64().unwrap() > 0, "{beside}");
    let rows = beside["rows"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["options"].as_u64().unwrap() > 0));
    let dials = report["dials"].as_array().unwrap();
    for dial in dials {
        let near = dial["from"] != "2_or_more";
        let expected = match near {
            true => json!(GAIN),
            false => Value::Null,
        };
        assert_eq!(dial["bend"]["gain"], expected, "{dial}");
    }
    if let Ok(written) = fs::read(place.path("bent/rule.json")) {
        let written: Value = serde_json::from_slice(&written).unwrap();
        assert_eq!(&written["rule"]["form"], form);
        assert_eq!(written["rule"]["bends_sha256"], *of("bend.json"));
        let (code, said) = bent(&place, "again", "bent/rule.json");
        assert_eq!((code, said), (REFUSED, Value::Null), "it bends already");
    }
}

#[test]
fn a_report_without_a_number_by_the_mean_makes_no_rule_and_no_reading_of_time() {
    let place = Place::new();
    passing(&place);
    let old = json!({"asked": {"answer": "judged"}, "years": [{"year": 2021, "number": 0.4}]});
    for held in [old, json!({"by_the_mean": []})] {
        fs::write(place.path("bend.json"), held.to_string()).unwrap();
        assert_eq!(bent(&place, "bent", "chosen/rule.json").0, REFUSED);
        assert_eq!(place.time_with_bends("bent", 1).0, REFUSED);
        assert!(!place.path("bent").exists());
    }
}
