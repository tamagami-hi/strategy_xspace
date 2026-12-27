use super::*;
use crate::check::REFUSED;
use crate::check_whatif::tests::{ran, small};
use crate::check_whatif_redraw::tests::Ready;
use crate::cli_whatif::{Folders, WhatIfArgs};
use std::fs;
use time::macros::date;

const DAYS: [Date; 2] = [date!(2021 - 01 - 06), date!(2021 - 01 - 07)];

fn asks(ready: &Ready, out: &str, threads: usize) -> PathsArgs {
    PathsArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders(out, threads)
        },
        past: ready.place.path("past.parquet"),
        rule: ready.place.path("chosen/rule.json"),
        days: DAYS.to_vec(),
        parts: Part::ALL.to_vec(),
        variant: None,
        paths: 120,
        seed: 1,
        exam: None,
    }
}

#[test]
fn a_try_on_named_days_says_so_on_its_first_line_and_writes_no_answer() {
    let ready = Ready::new();
    let (code, said) = judged_paths(&asks(&ready, "one", 1), &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let first = "A try on 2 named days. It judges nothing.";
    assert_eq!(said["first_line"], json!(first));
    let written = ["blind.json", "blind_key.json", "paths.json", "paths.txt"];
    assert_eq!(ready.place.listed("one"), written);
    let report = ready.place.json("one/paths.json");
    let starts = report["starts"].as_object().unwrap();
    assert_eq!((starts.len(), &starts["09:45"]["days"]), (12, &json!(2)));
    assert_eq!(starts["09:45"]["prices"]["days"], json!(2));
    assert_eq!(starts["09:45"]["cooling"]["days"], json!(2));
    assert_eq!(report["small_moves"]["days"], json!(2));
    let readings = report["ten_closest"]["readings"].as_array().unwrap();
    assert_eq!((readings.len(), &readings[1]["judges"]), (4, &json!(true)));
    let lines = &report["lines_reached"]["lines"]["each"];
    assert_eq!(lines["pivot"]["days"], json!(2));
    assert_eq!(report["told_apart"]["days"], json!(2));
    for name in ["one/blind.json", "one/blind_key.json"] {
        let packs = &ready.place.json(name)["packs"];
        assert_eq!(packs.as_array().unwrap().len(), 2, "{name}");
    }
    assert_eq!(report["variant"], json!("remembers_120"));
    assert_eq!(report["is_a_try"], json!(true));
    let missing = said["missing"].as_array().unwrap();
    assert!(missing.len() == 1 && missing[0].as_str().unwrap().starts_with("B9"));
    assert_eq!(ran(&WhatIfArgs::Paths(asks(&ready, "three", 3))).0, 0);
    let read = |folder: &str| fs::read(ready.place.path(folder).join("paths.json")).unwrap();
    assert!(read("one") == read("three"));
}

#[test]
fn a_shut_day_is_never_read_for_a_try() {
    let ready = Ready::new();
    let shut = PathsArgs {
        days: vec![DAYS[0], date!(2024 - 06 - 04)],
        ..asks(&ready, "shut", 1)
    };
    let (code, said) = ran(&WhatIfArgs::Paths(shut));
    assert_eq!((code, said), (REFUSED, Value::Null));
    assert!(!ready.place.path("shut").exists());
}

#[test]
fn a_run_on_all_free_days_chooses_first_and_judges_only_what_was_chosen() {
    let ready = Ready::new();
    let all = PathsArgs {
        days: vec![],
        paths: 100,
        ..asks(&ready, "all", 3)
    };
    let (code, said) = judged_paths(&all, &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let report = ready.place.json("all/paths.json");
    let variants = report["choice"]["variants"].as_array().unwrap();
    assert_eq!(variants.len(), VARIANTS.len());
    assert_eq!(report["choice"]["days"], json!(3));
    assert_eq!(report["variant"], report["choice"]["chosen"]);
    let late = &report["left_out"]["no_rule_for_its_year"]["09:45"];
    assert_eq!(late, &json!(["2020-12-29", "2020-12-30", "2020-12-31"]));
    let first = report["first_line"].as_str().unwrap();
    assert!(first.contains("the paths' marks: DOES NOT HOLD"), "{first}");
    let text = fs::read_to_string(ready.place.path("all").join("paths.txt")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!((lines.len(), lines[0]), (2, first));
    let rests_on = "The form was chosen on 3 days: 0 in 2020 (";
    assert!(lines[1].starts_with(rests_on), "{text}");
    assert!(lines[1].contains(", 3 in 2021 (1 expiry days, 1 with 1 day left"));
    let answered = ready.place.json("all/free_days.json");
    assert_eq!(answered["passed"], json!(false));
    assert_eq!(answered["variant"], report["variant"]);
    let groups = answered["vix_groups"].as_array().unwrap();
    assert_eq!((groups.len(), &groups[2]["below_x100"]), (3, &Value::Null));
}
