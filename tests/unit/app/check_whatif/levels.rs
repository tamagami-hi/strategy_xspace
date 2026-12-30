use super::*;
use crate::check::REFUSED;
use crate::check_whatif::tests::{COMMIT, ran};
use crate::check_whatif_redraw::tests::Ready;
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::cases::HEAD;
use std::fs;

fn asks(ready: &Ready, (out, threads): (&str, usize), cases: &[&str]) -> LevelsArgs {
    let path = ready.place.path("cases.csv");
    let lines = std::iter::once(HEAD).chain(cases.iter().copied());
    fs::write(
        &path,
        lines.map(|line| format!("{line}\n")).collect::<String>(),
    )
    .unwrap();
    LevelsArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders(out, threads)
        },
        past: ready.place.path("past_minutes"),
        rule: ready.place.path("chosen/rule.json"),
        cases: path,
    }
}

fn answers(ready: &Ready, out: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(ready.place.path(out).join("levels.csv")).unwrap();
    let line = |line: &str| line.split(',').map(str::to_string).collect();
    text.lines().skip(1).map(line).collect()
}

const CASES: [&str; 5] = [
    "2021-01-06,10:30,straddle,14100,300,09:50,14150,14100,",
    "2024-06-04,10:30,put,14100,100,,,,",
    "2021-01-06,14:00,put,14100,200,,,,",
    "2021-01-06,09:14,put,14100,200,,,,",
    "2021-01-06,10:30,put,99900,200,,,,",
];

#[test]
fn every_case_is_answered_in_its_place_and_a_shut_day_is_not_opened() {
    let ready = Ready::new();
    let (code, said) = ran(&WhatIfArgs::Levels(asks(&ready, ("one", 1), &CASES)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        [&said["days"], &said["cases"], &said["answered"]],
        [2, 5, 3]
    );
    assert_eq!(ready.place.listed("one"), ["levels.csv", "levels.json"]);
    let report = ready.place.json("one/levels.json");
    assert_eq!(report["commit"], json!(COMMIT));
    let past = past_sha256(&ready.place.path("past_minutes")).unwrap();
    assert_eq!(report["past_sha256"], json!(past));
    let answers = answers(&ready, "one");
    let numbers: Vec<&str> = answers.iter().map(|line| line[0].as_str()).collect();
    assert_eq!(numbers, ["1", "2", "3", "4", "5"]);
    assert_eq!([&answers[1][1], &answers[3][1]], [SHUT, "no_minute"]);
    let number = |field: &String| field.parse::<f64>().unwrap();
    let [below, above] = [&answers[0][6], &answers[0][7]].map(number);
    assert!(below < 14_100.0 && 14_100.0 < above, "{below} {above}");
    assert!(number(&answers[0][14]) > 0.0 && number(&answers[0][15]) > 0.0);
    assert_eq!(answers[0][16], "");
    assert_eq!(answers[2][7], "");
    assert_eq!(answers[4][6], "out_of_reach");
    let three = asks(&ready, ("three", 3), &CASES);
    assert_eq!(ran(&WhatIfArgs::Levels(three)).0, 0);
    let read = |out: &str| fs::read(ready.place.path(out).join("levels.csv")).unwrap();
    assert!(read("one") == read("three"));
}

#[test]
fn a_file_without_a_case_or_with_a_line_that_is_none_makes_no_folder() {
    let ready = Ready::new();
    for (out, cases) in [("none", &[][..]), ("wrong", &["2021-01-06,10:30"])] {
        let asked = asks(&ready, (out, 1), cases);
        assert_eq!(ran(&WhatIfArgs::Levels(asked)), (REFUSED, Value::Null));
        assert!(!ready.place.path(out).exists());
    }
}
