use super::*;
use crate::check_whatif::tests::{COMMIT, Place, ran};
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::days::Index;
use std::fs;

fn asked(folders: Folders) -> WhatIfArgs {
    in_steps(folders, false)
}

fn in_steps(folders: Folders, finer: bool) -> WhatIfArgs {
    WhatIfArgs::Bend(BendArgs {
        folders,
        underlying: Index::Nifty,
        finer,
    })
}

#[test]
fn the_number_is_written_with_its_days_and_the_same_on_one_thread_and_on_three() {
    let place = Place::new();
    let (code, said) = ran(&asked(place.folders("bend", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("bend"), ["bend.csv", "bend.json"]);
    let report = place.json("bend/bend.json");
    assert_eq!(
        [&report["commit"], &report["underlying"]],
        [&json!(COMMIT), &json!("NIFTY")]
    );
    assert_eq!(report["days"], said["days"]);
    assert_eq!(report["asked"]["answer"], said["answer"]);
    let left_out = report["left_out"].to_string();
    assert!(
        !left_out.contains("2024"),
        "no locked day is named: {left_out}"
    );
    let text = fs::read_to_string(place.path("bend/bend.csv")).unwrap();
    let mut days = text.lines().skip(1).map(|line| line.split(',').next());
    assert!(days.all(|date| !date.unwrap().starts_with("2024")));
    assert_eq!(ran(&asked(place.folders("three", 3))).0, 0);
    for name in place.listed("bend") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("bend") == read("three"), "{name}");
    }
}

#[test]
fn a_folder_without_a_free_day_writes_nothing_and_says_so() {
    let place = Place::new();
    let empty = place.path("candles");
    fs::create_dir(&empty).unwrap();
    let folders = Folders {
        candles: empty,
        ..place.folders("bend", 1)
    };
    assert_eq!(ran(&asked(folders)).0, crate::check::REFUSED);
    assert!(!place.path("bend").exists());
}

#[test]
fn finer_steps_are_named_in_the_report_and_without_them_it_says_nothing_of_steps() {
    let place = Place::new();
    assert_eq!(ran(&in_steps(place.folders("bend", 1), false)).0, 0);
    assert_eq!(ran(&in_steps(place.folders("finer", 1), true)).0, 0);
    let (coarse, finer) = (place.json("bend/bend.json"), place.json("finer/bend.json"));
    assert_eq!(coarse.get(NUMBER_APART), None);
    assert_eq!(finer[NUMBER_APART], 0.01);
    let rows = |folder: &str| {
        let text = fs::read_to_string(place.path(folder).join("bend.csv")).unwrap();
        text.lines().count()
    };
    assert_eq!(rows("bend"), rows("finer"));
}
