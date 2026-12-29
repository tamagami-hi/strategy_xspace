use super::*;
use crate::check_whatif::tests::{ran, small};
use crate::check_whatif_paths::judged_paths;
use crate::check_whatif_redraw::tests::Ready;
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::judging::VARIANTS;
use ssp_core::whatif::lock::Question;
use std::fs;

fn ready(passed: bool, change: impl Fn(&mut Value)) -> Ready {
    let ready = Ready::new();
    let sha256 = |file: &str| sha256_hex(&fs::read(ready.place.path(file)).unwrap());
    let mut answered = json!({
        "passed": passed,
        "variant": "like_120",
        "rule_sha256": sha256("chosen/rule.json"),
        "past_sha256": past_sha256(&ready.place.path("past_minutes")).unwrap(),
        "code_version": VERSION,
        "expiry_day_closes_by": EXPIRY_DAY_CLOSES_BY,
    });
    change(&mut answered);
    fs::write(ready.place.path("free_days.json"), answered.to_string()).unwrap();
    ready
}

fn asks(ready: &Ready, out: &str, open: bool) -> PathsArgs {
    PathsArgs {
        folders: Folders {
            candles: ready.place.path("candles"),
            ..ready.place.folders(out, 2)
        },
        past: ready.place.path("past_minutes"),
        rule: ready.place.path("chosen/rule.json"),
        days: vec![],
        parts: Part::ALL.to_vec(),
        variant: None,
        paths: 100,
        seed: 1,
        events: None,
        shares: None,
        exam: Some(PathsExam {
            question: Question::Paths2024,
            answered: ready.place.path("free_days.json"),
            openings: Some(ready.place.path("openings.json")),
            open,
        }),
    }
}

#[test]
fn the_locked_year_is_drawn_once_with_the_form_that_held_and_only_when_told() {
    let ready = ready(true, |_| {});
    let openings = || ready.place.json("openings.json").as_array().unwrap().len();
    let (code, said) = judged_paths(&asks(&ready, "exam", false), &small()).unwrap();
    assert_eq!((code, &said["opened"], openings()), (0, &json!(false), 0));
    assert_eq!((&said["days"], &said["ready"]), (&json!(3), &json!(1)));
    assert!(!ready.place.path("exam").exists());
    let (code, said) = judged_paths(&asks(&ready, "exam", true), &small()).unwrap();
    assert_eq!((code, &said["opened"], openings()), (0, &json!(true), 1));
    assert_eq!(
        ready.place.listed("exam"),
        ["answered.json", "exam.json", "exam.txt"]
    );
    let report = ready.place.json("exam/exam.json");
    assert_eq!(report["question"], json!("paths_2024"));
    assert_eq!(report["variant"], json!("like_120"));
    let days = &report["starts"]["09:45"]["days"];
    assert_eq!(*days, json!(1));
    let why = report["left_out"].as_object().unwrap().keys();
    assert_eq!(why.collect::<Vec<_>>(), ["no_smile"]);
    let beside = &report["drawn_from_the_days_before_the_year_alone"];
    assert_eq!(beside["starts"]["09:45"]["days"], *days);
    let text = fs::read_to_string(ready.place.path("exam/exam.txt")).unwrap();
    assert!(text.starts_with("paths_2024 on "), "{text}");
    assert_eq!(report["passed"], json!(false));
    let rule = chosen(&ready.place.path("chosen/rule.json")).unwrap();
    let method = |form| Method::of(&rule.rule, form);
    let bytes = fs::read(ready.place.path("exam/answered.json")).unwrap();
    let answers: Vec<answered::Answer> = serde_json::from_slice(&bytes).unwrap();
    let remembers = method(VARIANTS[3]);
    let one = answered::Answer {
        question: Question::Paths2024,
        method: remembers,
        rule_sha256: rule.sha256.clone(),
        passed: false,
    };
    assert_eq!(answers, std::slice::from_ref(&one));
    let locked = time::macros::date!(2024 - 06 - 04);
    let passed = answered::Answer {
        passed: true,
        ..one
    };
    let opens = |passed: &answered::Answer, form| {
        let answered = answered::Answered::of(std::slice::from_ref(passed), method(form));
        answered.may_start(ssp_core::whatif::days::Index::Nifty, locked)
    };
    assert!(opens(&passed, VARIANTS[3]) && !opens(&passed, VARIANTS[0]));
    assert!(answered::Answered::read(&ready.place.path("exam"), remembers, &rule.sha256).is_ok());
    let again = judged_paths(&asks(&ready, "again", true), &small()).unwrap();
    assert_eq!((again.0, openings()), (0, 2));
    let other = PathsArgs {
        folders: Folders {
            commit: "b".repeat(40),
            ..asks(&ready, "other", true).folders
        },
        ..asks(&ready, "other", true)
    };
    let refused = judged_paths(&other, &small()).unwrap_err();
    assert!(refused.contains("commit"), "{refused}");
    assert_eq!(openings(), 2);
}

#[test]
fn a_form_that_failed_or_was_answered_with_other_files_opens_nothing() {
    let failed = ready(false, |_| {});
    let why = judged_paths(&asks(&failed, "exam", true), &small()).unwrap_err();
    assert!(why.contains("the locks stay shut"), "{why}");
    for (key, what) in [
        ("rule_sha256", "rule"),
        ("past_sha256", "past"),
        ("code_version", "build"),
        ("expiry_day_closes_by", "close"),
    ] {
        let other = ready(true, |answered| answered[key] = json!("another"));
        let why = judged_paths(&asks(&other, "exam", true), &small()).unwrap_err();
        assert!(why.contains(&format!("another {what}")), "{why}");
        assert_eq!(other.place.json("openings.json"), json!([]));
    }
    let unnamed = ready(true, |answered| answered["variant"] = json!("other"));
    let (code, _) = ran(&WhatIfArgs::Paths(asks(&unnamed, "exam", true)));
    assert_eq!(code, REFUSED);
    assert_eq!(unnamed.place.json("openings.json"), json!([]));
}
