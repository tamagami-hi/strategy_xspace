use super::*;
use crate::check_whatif::tests::{COMMIT, Place, ran};
use crate::cli_whatif::WhatIfArgs;
use std::fs;

#[test]
fn the_past_s_table_is_written_from_the_free_days_with_a_report_beside_it() {
    let place = Place::new();
    let (code, said) = ran(&WhatIfArgs::Past(place.folders("past", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("past"), ["NIFTY", "past.json"]);
    let report = place.json("past/past.json");
    let named = [&report["commit"], &report["underlying"]];
    assert_eq!(named, [&json!(COMMIT), &json!("NIFTY")]);
    assert_eq!(report["schema"], json!(1));
    let days = said["days"].as_u64().unwrap();
    assert_eq!(
        (said["added"].as_u64(), said["rows"].as_u64()),
        (Some(days), Some(days * 376))
    );
    let known = &report["known"];
    assert_eq!(known["spot"], json!(days * 376));
    let marks = known["smile"].as_u64().unwrap();
    assert!(marks > days * 50 && marks <= days * 75, "{known}");
    assert!(known["gap"].as_u64().unwrap() > days * 60, "{known}");
    let locked = said["left_out"].to_string();
    assert!(!locked.contains("2024"), "no locked day is named: {locked}");
    assert_eq!(ran(&WhatIfArgs::Past(place.folders("three", 3))).0, 0);
    let years = place.listed("past/NIFTY");
    assert!(!years.is_empty() && years == place.listed("three/NIFTY"));
    let years = years.iter().map(|year| format!("NIFTY/{year}"));
    for name in years.chain(["past.json".to_string()]) {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("past") == read("three"), "{name}");
    }
}

#[test]
fn a_folder_without_a_free_day_writes_nothing_and_says_so() {
    let place = Place::new();
    let empty = place.path("candles");
    fs::create_dir(&empty).unwrap();
    let folders = Folders {
        candles: empty,
        ..place.folders("past", 1)
    };
    let (code, _) = ran(&WhatIfArgs::Past(folders));
    assert_eq!(code, crate::check::REFUSED);
    assert!(!place.path("past").exists());
}
