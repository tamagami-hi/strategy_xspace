use super::*;
use crate::check::REFUSED;
use crate::check_whatif::tests::{ran, small};
use crate::check_whatif_redraw::tests::Ready;
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::judging::WITH_A_LIKE_MORNING;
use ssp_core::whatif::sharp_ends::After;
use std::fs;
use time::macros::date;

const DAYS: [Date; 2] = [date!(2021 - 01 - 06), date!(2021 - 01 - 07)];

fn asks(ready: &Ready, out: &str, threads: usize) -> PathsArgs {
    PathsArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders(out, threads)
        },
        past: ready.place.path("past_minutes"),
        rule: ready.place.path("chosen/rule.json"),
        days: DAYS.to_vec(),
        parts: Part::ALL.to_vec(),
        variant: None,
        paths: 120,
        seed: 1,
        exam: None,
        events: None,
        shares: None,
    }
}

#[test]
fn a_try_on_named_days_says_so_on_its_first_line_and_writes_no_answer() {
    let ready = Ready::new();
    let (code, said) = judged_paths(&asks(&ready, "one", 1), &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let first = "A try on 2 named days. It judges nothing.";
    assert_eq!(said["first_line"], json!(first));
    let written = [
        "blind.json",
        "blind_key.json",
        CLOSES_FILE,
        "paths.json",
        "paths.txt",
    ];
    assert_eq!(ready.place.listed("one"), written);
    let closes = fs::read_to_string(ready.place.path("one").join(CLOSES_FILE)).unwrap();
    assert!(
        closes
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("2021-01-06,09:45,")
    );
    let report = ready.place.json("one/paths.json");
    let starts = report["starts"].as_object().unwrap();
    assert_eq!((starts.len(), &starts["09:45"]["days"]), (12, &json!(2)));
    let each = starts.values().map(|start| start["days"].as_u64().unwrap());
    assert_eq!(closes.lines().count() as u64, 1 + each.sum::<u64>());
    assert_eq!(starts["09:45"]["prices"]["days"], json!(2));
    assert_eq!(starts["09:45"]["cooling"]["days"], json!(2));
    assert_eq!(report["small_moves"]["days"], json!(2));
    let readings = report["ten_closest"]["readings"].as_array().unwrap();
    assert_eq!((readings.len(), &readings[1]["judges"]), (4, &json!(true)));
    let lines = &report["lines_reached"]["lines"]["each"];
    assert_eq!(lines["pivot"]["days"], json!(2));
    assert_eq!(report["told_apart"]["days"], json!(2));
    let stays = &report["the_closest_all_day"]["starts"]["09:45"];
    let majority = &report["the_majority"]["days"];
    assert_eq!((&stays["days"], majority), (&json!(2), &json!(2)));
    let real_days = &report["three_things_of_real_days"];
    assert_eq!(real_days["anticipation"], json!("no events given"));
    assert_eq!(real_days["trap"].as_array().unwrap().len(), 6);
    assert_eq!(report["events"], Value::Null);
    assert_eq!(report["what_if_a_share_moves"], json!("no shares given"));
    let pays = &report["the_straddle_on_expiry_days"];
    assert_eq!(pays["passes"], json!(false));
    for name in ["one/blind.json", "one/blind_key.json"] {
        let packs = &ready.place.json(name)["packs"];
        assert_eq!(packs.as_array().unwrap().len(), 2, "{name}");
    }
    assert_eq!(report["variant"], json!("like_120"));
    assert_eq!(report["is_a_try"], json!(true));
    let missing = said["missing"].as_array().unwrap();
    assert!(missing.len() == 1 && missing[0].as_str().unwrap().starts_with("B9"));
    assert_eq!(ran(&WhatIfArgs::Paths(asks(&ready, "three", 3))).0, 0);
    let read = |folder: &str| fs::read(ready.place.path(folder).join("paths.json")).unwrap();
    assert!(read("one") == read("three"));
}

#[test]
fn the_form_of_a_like_morning_and_the_starts_before_the_first_are_asked_by_name() {
    let ready = Ready::new();
    let asked = PathsArgs {
        parts: vec![Part::EarlyStarts],
        variant: Some(WITH_A_LIKE_MORNING),
        ..asks(&ready, "early", 1)
    };
    let (code, said) = judged_paths(&asked, &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let report = ready.place.json("early/paths.json");
    assert_eq!(report["variant"], "whole_day_with_a_like_morning");
    let early = report["starts_before_the_first"].as_object().unwrap();
    let days = early.values().map(|start| start["days"].as_u64().unwrap());
    let days: Vec<u64> = days.collect();
    let lines = days.iter().sum::<u64>();
    assert!(days.len() == 5 && lines > 0, "{}", report["left_out"]);
    let closes = fs::read_to_string(ready.place.path("early").join(CLOSES_FILE)).unwrap();
    assert_eq!(closes.lines().count() as u64, 1 + lines);
}

#[test]
fn the_ends_after_sharp_moves_are_asked_every_quarter_of_an_hour_and_by_name() {
    let ready = Ready::new();
    let asked = PathsArgs {
        parts: vec![Part::SharpMoves],
        ..asks(&ready, "sharp", 1)
    };
    let (code, said) = judged_paths(&asked, &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let report = ready.place.json("sharp/paths.json");
    let told = &report["after_sharp_moves"]["all_years"]["30_minutes"];
    let groups = After::ALL.map(|after| told[after.name()]["starts"].as_f64().unwrap());
    let left_out = report["left_out"].as_object().unwrap().values();
    let left_out = left_out.flat_map(|starts| starts.as_object().unwrap().values());
    let left_out: usize = left_out.map(|days| days.as_array().unwrap().len()).sum();
    let asked = groups.iter().sum::<f64>() + left_out as f64;
    assert_eq!((asked, groups.iter().sum::<f64>() > 20.0), (42.0, true));
}

#[test]
fn the_straddle_s_band_is_counted_once_a_day_where_its_prices_are_judged_and_by_name() {
    let ready = Ready::new();
    let asked = PathsArgs {
        parts: vec![Part::StraddleBand, Part::Prices],
        ..asks(&ready, "band", 1)
    };
    let (code, said) = judged_paths(&asked, &small()).unwrap();
    assert_eq!(code, 0, "{said}");
    let report = ready.place.json("band/paths.json");
    let told = &report["the_straddles_band"];
    let days = told["days"].as_array().unwrap();
    let priced = report["starts"]["09:45"]["prices"]["days"]
        .as_u64()
        .unwrap();
    assert!(priced > 0, "{told}");
    assert_eq!(days.len() as u64, priced);
    assert_eq!(told["asked_from"], json!(["09:45"]));
    let last = told["last_days"].as_u64().unwrap();
    assert_eq!((last, &days[0]["the_line_stands"]), (20, &json!(false)));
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
fn a_run_on_all_free_days_that_takes_no_form_judges_none_and_answers_nothing() {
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
    assert_eq!(report["choice"]["chosen"], Value::Null);
    assert_eq!(report["variant"], Value::Null);
    assert!(report.get("gate").is_none());
    let first = report["first_line"].as_str().unwrap();
    assert!(first.ends_with("so none is judged."), "{first}");
    let text = fs::read_to_string(ready.place.path("all").join("paths.txt")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!((lines.len(), lines[0]), (1 + VARIANTS.len(), first));
    let rests_on = "The form was chosen on 3 days: 0 in 2020 (";
    assert!(lines[1].starts_with(rests_on), "{text}");
    assert!(lines[1].contains(", 3 in 2021 (1 expiry days, 1 with 1 day left"));
    for (line, form) in lines[2..].iter().zip(&VARIANTS[1..]) {
        assert!(line.starts_with(&form_name(*form)), "{line}");
        assert!(line.contains("not taken"), "{line}");
    }
    assert!(!ready.place.path("all/free_days.json").exists());
}

#[test]
fn the_answer_of_a_form_that_was_taken_names_it_and_its_groups() {
    let found = judged(&[], &Part::ALL);
    for form in &VARIANTS[1..] {
        let answer = super::answered(*form, &found, (3, Some([1_250.0, 1_800.0])), ["r", "p"]);
        assert_eq!(answer["passed"], json!(false));
        assert_eq!(answer["variant"], json!(form_name(*form)));
        let method = &answer["method"];
        let named = [&method["every_day"], &method["like"], &method["whole"]];
        let of = [form.every_day, form.like, form.whole];
        assert_eq!(named, [&json!(of[0]), &json!(of[1]), &json!(of[2])]);
        let groups = answer["vix_groups"].as_array().unwrap();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0]["below_x100"], json!(1_250.0));
        assert_eq!(groups[2]["below_x100"], Value::Null);
    }
}
