use super::{FOLLOW, MAY};
use crate::check_whatif::tests::{Place, asked, ran};
use crate::cli_whatif::{MeasureArgs, WhatIfArgs};
use serde_json::{Value, json};
use std::fs;

#[test]
fn the_version_that_follows_stands_beside_the_rule_and_changes_nothing_of_it() {
    let place = Place::new();
    let (code, _) = place.measure("plain", 1, true);
    assert_eq!(code, 0);
    let (code, said) = ran(&WhatIfArgs::Measure(MeasureArgs {
        follow: true,
        ..asked(place.folders("follows", 1), true)
    }));
    let plain = place.json("plain/measure.json");
    let mut report = place.json("follows/measure.json");
    let follows = report.as_object_mut().unwrap().remove(FOLLOW).unwrap();
    assert_eq!(report, plain);
    for file in ["rule.json", "days.csv", "own.csv", "nights.csv"] {
        let of = |out: &str| fs::read(place.path(&format!("{out}/{file}"))).unwrap();
        assert!(of("plain") == of("follows"), "{file}");
    }
    assert_eq!((code, &said[FOLLOW][MAY]), (0, &follows[MAY]));
    assert_ne!(follows[MAY], json!(null));
    let simple = |of: &Value| -> Vec<Value> {
        let rows = of["errors"].as_array().unwrap().iter();
        let names = ["by", "of", "after", "days", "options", "m", "k"];
        rows.map(|row| json!(names.map(|name| row[name].clone())))
            .collect()
    };
    assert_eq!(simple(&follows), simple(&plain), "the same options");
    assert!(follows["errors"][0]["that_follows"].is_f64());
    let days = follows["beside_the_rule"][0]["days"].as_u64().unwrap();
    assert!((1..=4).contains(&days), "{days}");
    let marks = |of: &Value| of["each"].as_array().unwrap().len();
    assert_eq!(marks(&follows["marks"]), marks(&plain["marks"]));
    assert_eq!(follows["left_out"], json!([]));
}
