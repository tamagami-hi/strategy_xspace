use super::*;
use crate::check_whatif::later::tests::asked;
use crate::check_whatif::tests::{COMMIT, Place, passing, ran, small};
use crate::cli_whatif::WhatIfArgs;
use std::fs;

fn args(place: &Place, out: &str, threads: usize) -> LaterArgs {
    LaterArgs {
        ceiling: true,
        ..asked(place, out, threads)
    }
}

#[test]
fn the_ceiling_is_told_for_every_group_in_a_file_of_its_own() {
    let place = Place::new();
    passing(&place);
    let (code, said) = ran(&WhatIfArgs::Later(args(&place, "ceiling", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("ceiling"), ["ceiling.json"]);
    let report = place.json("ceiling/ceiling.json");
    assert_eq!(report["commit"], json!(COMMIT));
    let days = |name: &str| report["groups"][name]["days"].clone();
    let later = ["2", "3", "4_or_more", "2_or_more"].map(days);
    assert_eq!(later, [1, 0, 0, 1].map(|days| json!(days)));
    let last_two = ["0", "1"].map(|name| days(name).as_u64().unwrap());
    assert_eq!(
        said["days"].as_u64().unwrap(),
        1 + last_two.iter().sum::<u64>()
    );
    for forward in ["as_the_rule_has_it", "at_the_real_forward"] {
        let two = &report["groups"]["2"][forward];
        for part in [
            "numbers",
            "shifts",
            "shifts_by_the_hour",
            "numbers_and_shifts",
        ] {
            assert!(two[part]["the_three_added"].is_object(), "{forward} {part}");
        }
        assert!(report["groups"]["1"][forward]["numbers"].is_null());
    }
    assert_eq!(said["a_search_is_built"], report["a_search_is_built"]);
    let left_out = report["left_out"].to_string();
    assert!(
        left_out.contains(NO_RULE) && !left_out.contains("2024-"),
        "{left_out}"
    );

    assert_eq!(ran(&WhatIfArgs::Later(args(&place, "three", 3))).0, 0);
    let read = |folder: &str| fs::read(place.path(folder).join("ceiling.json")).unwrap();
    assert!(read("ceiling") == read("three"));
}

#[test]
fn a_file_that_is_no_chosen_rule_is_refused_before_a_day_is_read() {
    let place = Place::new();
    let refused = ceiling(&args(&place, "ceiling", 1), &small()).unwrap_err();
    assert!(refused.contains("rule.json: no rule"), "{refused}");
    assert!(!place.path("ceiling").exists());
}
