use super::*;
use crate::check_whatif::tests::{COMMIT, ran, small};
use crate::check_whatif_redraw::tests::{Ready, rows};
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::past_file::add_days;
use std::fs;
use std::path::PathBuf;
use time::macros::date;

const NEXT_YEAR: [Date; 5] = [
    date!(2021 - 01 - 01),
    date!(2021 - 01 - 04),
    date!(2021 - 01 - 05),
    date!(2021 - 01 - 06),
    date!(2021 - 01 - 07),
];
const SHUT: [Date; 3] = [
    date!(2024 - 01 - 02),
    date!(2024 - 01 - 03),
    date!(2026 - 12 - 28),
];

fn asks(ready: &Ready, out: &str, threads: usize) -> EarlyArgs {
    EarlyArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders(out, threads)
        },
        past: ready.place.path("past_minutes"),
    }
}

#[test]
fn a_year_of_the_past_is_judged_at_six_starts_by_the_days_before_it() {
    let ready = Ready::new();
    let days = NEXT_YEAR.into_iter().chain(SHUT);
    let days: Vec<(Date, usize)> = days.zip(500..).collect();
    let days: Vec<(Date, (Date, usize))> = days.into_iter().map(|day| (day.0, day)).collect();
    let read = |day: &(Date, usize)| Ok((rows(day.0, day.1), Default::default()));
    add_days(&ready.place.path("past_minutes"), &days, |_| false, 1, read).unwrap();
    let (code, said) = ran(&WhatIfArgs::Early(asks(&ready, "one", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(ready.place.listed("one"), ["early.json"]);
    let report = ready.place.json("one/early.json");
    let named = [&report["commit"], &report["underlying"]];
    assert_eq!(named, [&json!(COMMIT), &json!("NIFTY")]);
    assert_eq!(report["past_sha256"].as_str().unwrap().len(), 64);
    let past = &report["past"];
    assert_eq!(past["days_read"].as_u64(), Some(145));
    assert_eq!(
        [&past["days_not_read"], &said["days_not_read"]],
        [&json!(3), &json!(3)]
    );
    let not_read = past["not_read"].as_array().unwrap().iter();
    let not_read: Vec<_> = not_read
        .map(|of| (of["reason"].as_str().unwrap(), of["days"].as_u64().unwrap()))
        .collect();
    assert_eq!(not_read, [("locked", 2), ("never_judged", 1)]);
    let few = report["left_out"].to_string();
    assert!(few.contains(FEW_PAST_DAYS), "{few}");
    let days = report["days"].as_u64().unwrap();
    let judged = report["judged_days"].as_u64().unwrap();
    assert!((4..=5).contains(&judged) && days > 30, "{judged} {days}");
    let years = report["years"].as_array().unwrap();
    assert_eq!((years.len(), &years[0]["year"]), (1, &json!(2021)));
    let starts = report["starts"].as_array().unwrap().iter();
    let starts: Vec<&str> = starts
        .map(|start| start["start"].as_str().unwrap())
        .collect();
    let expected = ["09:20", "09:25", "09:30", "09:35", "09:40", "09:45"];
    assert_eq!(starts, expected);
    let named = [&said["days"], &said["passes"]];
    assert_eq!(named, [&report["days"], &report["passes"]]);
    assert_eq!(ran(&WhatIfArgs::Early(asks(&ready, "three", 3))).0, 0);
    let read = |folder: &str| fs::read(ready.place.path(folder).join("early.json")).unwrap();
    assert!(read("one") == read("three"), "threads change nothing");
}

#[test]
fn a_past_of_one_year_or_none_is_refused_and_nothing_is_written() {
    let ready = Ready::new();
    let refused = early(&asks(&ready, "none", 1), &small()).unwrap_err();
    assert!(refused.contains("no year of the past"), "{refused}");
    let nowhere = EarlyArgs {
        past: PathBuf::from("/nowhere"),
        ..asks(&ready, "none", 1)
    };
    let refused = early(&nowhere, &small()).unwrap_err();
    assert!(refused.contains("/nowhere"), "{refused}");
    assert!(!ready.place.path("none").exists());
}
