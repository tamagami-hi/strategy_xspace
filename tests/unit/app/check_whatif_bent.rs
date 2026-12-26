use crate::check::REFUSED;
use crate::check_whatif::tests::{Place, passing, ran};
use crate::cli_whatif::{BentArgs, MeasureArgs, WhatIfArgs};
use serde_json::{Value, json};
use ssp_core::whatif::days::Index;
use std::fs;

fn report(place: &Place, answer: &str) {
    let years = [2021, 2022, 2023, 2024, 2025, 2026, 2027];
    let years = years.map(|year| json!({"year": year, "number": 0.4}));
    let report = json!({"asked": {"answer": answer}, "years": years});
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
    report(&place, "judged");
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
    let dials = report["dials"].as_array().unwrap();
    for dial in dials {
        let near = dial["from"] != "2_or_more";
        let expected = match near {
            true => json!(0.4),
            false => Value::Null,
        };
        assert_eq!(dial["bend"], expected, "{dial}");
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
fn a_number_that_was_dropped_or_is_not_known_makes_no_rule() {
    let place = Place::new();
    passing(&place);
    for answer in ["dropped", "not_known"] {
        report(&place, answer);
        assert_eq!(bent(&place, "bent", "chosen/rule.json").0, REFUSED);
        assert!(!place.path("bent").exists());
    }
}
