use super::*;
use crate::check_whatif::tests::{COMMIT, Place, admin, passed_as, passing, ran, small, what_if};
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::whatif::rule::ChosenRule;
use std::fs;
use std::path::PathBuf;

#[path = "../core/whatif/quoted.rs"]
mod quoted;
#[path = "whatif_archive.rs"]
mod whatif_archive;

fn exam(args: ExamArgs) -> (u8, Value) {
    ran(&WhatIfArgs::Exam(args))
}

fn dry(args: ExamArgs) -> ExamArgs {
    ExamArgs {
        open: false,
        ..args
    }
}

fn into(place: &Place, args: ExamArgs, out: &str) -> ExamArgs {
    let folders = Folders {
        out: place.path(out),
        ..args.folders
    };
    ExamArgs { folders, ..args }
}

fn openings_of(place: &Place) -> Vec<Value> {
    let held = place.json("openings.json");
    held.as_array().unwrap().clone()
}

#[test]
fn an_exam_says_what_it_would_judge_and_opens_nothing_until_told() {
    let place = Place::new();
    passing(&place);
    let asks = || place.asks(Question::Rule2024);
    let unrecorded = ExamArgs {
        openings: None,
        ..dry(asks())
    };
    let expected = json!({"question": "rule_2024", "opened": false, "refused": null,
        "days": 3, "ready": 1, "read_for_study": [], "admin_rows_are_the_rule_s": true,
        "not_ready": [{"reason": "day_not_held", "days": 1, "dates": ["2024-01-02"],
                       "first": "2024-01-02", "last": "2024-01-02"},
                      {"reason": "no_vix", "days": 1, "dates": ["2024-01-03"],
                       "first": "2024-01-03", "last": "2024-01-03"}]});
    assert_eq!(exam(unrecorded), (0, expected.clone()));
    assert_eq!(exam(dry(asks())), (0, expected));
    assert!(!place.path("exam").exists());
    assert_eq!(openings_of(&place).len(), 0);
    let (code, said) = exam(asks());
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("exam"), ["days.csv", "exam.json", "gaps.csv"]);
    let report = place.json("exam/exam.json");
    assert_eq!(report["question"], "rule_2024");
    assert_eq!(report["days"]["judged"], 1);
    assert_eq!(report["marks"]["each"].as_array().unwrap().len(), 3);
    let opening = &openings_of(&place)[0];
    assert_eq!(opening["question"], "rule_2024");
    assert_eq!(opening["commit"], COMMIT);
    assert_eq!(report["opening"], *opening);
    assert_eq!(report["inputs"], opening["inputs"]);
    assert_eq!(report["inputs"]["files"], 40, "the clock's and 2024's own");
    let rule = fs::read(place.path("chosen/rule.json")).unwrap();
    assert_eq!(report["rule"]["sha256"], sha256_hex(&rule));
    assert_eq!(report["rule"]["sha256"], opening["rule_sha256"]);
    assert_eq!(report["rule"]["commit"], COMMIT);
    assert_eq!(report["rule"]["version"], 1);
}

#[test]
fn the_same_question_may_be_asked_again_and_gives_the_same_answer() {
    let place = Place::new();
    passing(&place);
    assert_eq!(exam(place.asks(Question::Rule2024)).0, 0);
    fs::create_dir(place.path("copied")).unwrap();
    let copy = place.path("copied/rule.json");
    fs::copy(place.path("chosen/rule.json"), &copy).unwrap();
    let again = ExamArgs {
        rule: copy,
        ..into(&place, place.asks(Question::Rule2024), "again")
    };
    let (code, said) = exam(again);
    assert_eq!(code, 0, "{said}");
    let held = openings_of(&place);
    assert_eq!(held.len(), 2, "each attempt is written");
    let mut reports = ["exam/exam.json", "again/exam.json"].map(|file| place.json(file));
    assert_eq!(reports[1]["opening"], held[1]);
    for report in &mut reports {
        report["opening"] = Value::Null;
    }
    assert_eq!(reports[0], reports[1]);
    let days = |folder: &str| fs::read(place.path(folder).join("days.csv")).unwrap();
    assert_eq!(days("exam"), days("again"));
}

#[test]
fn another_rule_other_rows_or_another_commit_never_open_the_question_again() {
    let place = Place::new();
    passing(&place);
    assert_eq!(exam(place.asks(Question::Rule2024)).0, 0);
    let held = openings_of(&place);
    let mut folders = place.folders("other", 1);
    folders.commit = "0000000".to_string();
    let measured = crate::cli_whatif::MeasureArgs {
        folders,
        underlying: ssp_core::whatif::days::Index::Nifty,
        choose: true,
        clock_all_alike: false,
        dials_remember: false,
        bent: None,
        finer: false,
        follow: false,
    };
    assert_eq!(ran(&WhatIfArgs::Measure(measured)).0, 0);
    passed_as(&place, "other");
    let refused = |args: ExamArgs, changed: &str| {
        for args in [dry(args.clone()), args] {
            let refused = examined(&args, &small()).unwrap_err();
            let expected = format!("and its {changed} changed");
            assert!(refused.contains(&expected), "{refused}");
        }
        assert!(!place.path("next").exists());
        assert_eq!(openings_of(&place), held);
    };
    let next = || into(&place, place.asks(Question::Rule2024), "next");
    let other_rule = ExamArgs {
        rule: place.path("other/rule.json"),
        ..next()
    };
    refused(other_rule, "rule");
    let mut other_commit = next();
    other_commit.folders.commit = "0000000".to_string();
    refused(other_commit, "commit");
    let mut rows = admin("2010-01-01");
    rows["risk_free_rates"][0]["rate_ppb"] = json!(90_000_000);
    fs::write(place.path("admin.json"), rows.to_string()).unwrap();
    refused(next(), "admin rows");
}

#[test]
fn an_exam_is_refused_before_anything_is_opened() {
    let place = Place::new();
    let unopened = |place: &Place| {
        assert_eq!(exam(place.asks(Question::Rule2024)).0, 1);
        assert_eq!(place.json("openings.json"), json!([]));
        assert!(!place.path("exam").exists());
    };
    fs::write(place.path("openings.json"), "[]").unwrap();
    unopened(&place);
    assert_eq!(place.measure("chosen", 1, true).0, 0);
    unopened(&place);
    let path = place.path("chosen/rule.json");
    let rule = ChosenRule::read(&path).unwrap();
    let refit = |change: &dyn Fn(&mut ChosenRule)| {
        let mut rule = rule.clone();
        rule.marks_passed = true;
        change(&mut rule);
        rule.write(&path).unwrap();
    };
    refit(&|rule| rule.marks_sha256 = "00".to_string());
    unopened(&place);
    refit(&|rule| rule.years.retain(|held| held.year != 2024));
    unopened(&place);
    refit(&|_| {});
    place.write_admin("2024-10-01");
    unopened(&place);
    place.write_admin("2010-01-01");
    fs::create_dir(place.path("exam")).unwrap();
    assert_eq!(exam(place.asks(Question::Rule2024)).0, 1);
    assert_eq!(place.json("openings.json"), json!([]));
    fs::remove_dir(place.path("exam")).unwrap();
    fs::remove_file(place.path("openings.json")).unwrap();
    assert_eq!(exam(place.asks(Question::Rule2024)).0, 1);
    assert!(!place.path("openings.json").exists(), "it is made by hand");
    assert!(!place.path("exam").exists());
    fs::write(place.path("openings.json"), "[]").unwrap();
    assert_eq!(exam(place.asks(Question::Rule2024)).0, 0);
}

#[test]
fn a_question_stays_shut_while_one_admin_row_would_make_a_day_ready() {
    let place = Place::new();
    passing(&place);
    let mut rows = admin("2010-01-01");
    rows["risk_free_rates"][0]["effective_from"] = json!("2024-01-04");
    fs::write(place.path("admin.json"), rows.to_string()).unwrap();
    for args in [
        dry(place.asks(Question::Rule2024)),
        place.asks(Question::Rule2024),
    ] {
        let (code, said) = exam(args);
        assert_eq!((code, &said["ready"]), (1, &json!(1)), "{said}");
        let refused = said["refused"].as_str().unwrap();
        assert!(refused.contains("2024-01-03 ready (no_rate)"), "{refused}");
    }
    assert_eq!(openings_of(&place).len(), 0);
}

fn over(place: &Place, chains: impl Fn(&Path)) -> ExamArgs {
    let candles = place.path("candles");
    if !candles.exists() {
        let copied = std::process::Command::new("cp")
            .arg("-r")
            .args([what_if(), candles.clone()])
            .status();
        assert!(copied.unwrap().success());
    }
    for day in ["2024-01-03", "2024-01-04"] {
        chains(&candles.join(format!("1MIN/CHAIN/NSE/NIFTY/2024/{day}.bin.zst")));
    }
    let args = place.asks(Question::Rule2024);
    let folders = Folders {
        candles,
        ..args.folders
    };
    ExamArgs { folders, ..args }
}

#[test]
fn a_file_that_cannot_be_opened_refuses_the_exam_before_the_record() {
    let place = Place::new();
    passing(&place);
    let broken = over(&place, |chain| {
        fs::remove_file(chain).unwrap();
        std::os::unix::fs::symlink("/no/such/file", chain).unwrap();
    });
    let refused = examined(&broken, &small()).unwrap_err();
    assert!(refused.contains("cannot be opened"), "{refused}");
    assert_eq!(openings_of(&place).len(), 0);
    assert!(!place.path("exam").exists());
}

#[test]
fn an_exam_that_judges_no_day_fails_and_the_same_question_may_be_asked_again() {
    let place = Place::new();
    passing(&place);
    let whole = |chain: &Path| {
        let own = chain.strip_prefix(place.path("candles")).unwrap();
        fs::copy(what_if().join(own), chain).unwrap();
    };
    let damaged = |chain: &Path| {
        let size = fs::metadata(chain).unwrap().len();
        fs::write(chain, vec![7; size as usize]).unwrap();
    };
    for attempt in 1..=2 {
        let (code, said) = exam(over(&place, damaged));
        assert_eq!((code, &said["opened"]), (1, &json!(true)), "{said}");
        assert_eq!(said["judged"], 0);
        assert_eq!(said.get("marks"), None, "{said}");
        let reasons = said["left_out"].as_array().unwrap();
        assert!(reasons.iter().any(|row| row["reason"] == "no_expiry"));
        assert!(!place.path("exam").exists());
        assert_eq!(openings_of(&place).len(), attempt);
    }
    let (code, said) = exam(over(&place, whole));
    assert_eq!((code, &said["judged"]), (0, &json!(1)), "{said}");
    let longer = over(&place, |chain| {
        whole(chain);
        let mut bytes = fs::read(chain).unwrap();
        bytes.push(0);
        fs::write(chain, bytes).unwrap();
    });
    let refused = examined(&into(&place, longer, "longer"), &small()).unwrap_err();
    assert!(refused.contains("and its files changed"), "{refused}");
}

#[test]
fn sensex_without_a_day_opens_nothing() {
    let place = Place::new();
    passing(&place);
    let (code, said) = exam(place.asks(Question::RuleSensex));
    assert_eq!((code, said["ready"].as_u64()), (1, Some(0)));
    assert_eq!(said["refused"], "no day is ready");
    assert_eq!(openings_of(&place).len(), 0);
}

#[test]
fn the_exam_against_bid_and_ask_reads_the_archive_s_days_and_gives_no_mark() {
    let place = Place::new();
    passing(&place);
    let (code, said) = exam(dry(place.asks(Question::RuleQuotes)));
    assert_eq!(code, 0, "{said}");
    assert_eq!((&said["days"], &said["ready"]), (&json!(6), &json!(4)));
    assert_eq!(
        said["not_ready"],
        json!([{"reason": "no_vix", "days": 2, "dates": ["2026-10-19", "2026-10-28"],
                "first": "2026-10-19", "last": "2026-10-28"}]),
        "26 and 27 October were read for study and are not asked for"
    );
    assert_eq!(said["read_for_study"], json!(["2026-10-26", "2026-10-27"]));
    let quotes: PathBuf = place.path("quotes");
    whatif_archive::a_whole_monday(&quotes);
    let (code, said) = exam(ExamArgs {
        archive: Some(quotes),
        ..place.asks(Question::RuleQuotes)
    });
    assert_eq!(code, 0, "{said}");
    assert_eq!((&said["judged"], &said["marks"]), (&json!(1), &json!({})));
    let report = place.json("exam/exam.json");
    assert_eq!(report["marks"], Value::Null);
    assert_eq!(report["days"]["first"], "2026-11-02");
    assert_eq!(report["left_out"][0]["reason"], "no_vix");
    assert_eq!(report["widest_spread"], 0.10);
    let close = report["about_the_close"].as_str().unwrap();
    assert!(close.contains("same for every rule"), "{close}");
    let auction = report["about_the_auction"].as_str().unwrap();
    assert!(auction.contains("August 2026 alone"), "{auction}");
    assert!(report["missed"]["quote_wide"].as_u64() > Some(0));
    assert_eq!(openings_of(&place)[0]["question"], "rule_quotes");
}

#[test]
fn the_past_is_named_by_its_file_or_by_every_year_of_its_folder() {
    let root = tempfile::TempDir::new().unwrap();
    let of = |name: &str| past_sha256(&root.path().join(name)).unwrap();
    let write = |name: &str, held: &str| fs::write(root.path().join(name), held).unwrap();
    fs::create_dir(root.path().join("NIFTY")).unwrap();
    write("one.parquet", "all");
    write("NIFTY/2023.parquet", "later");
    write("NIFTY/2022.parquet", "first");
    write("NIFTY/2024.parquet.partial", "half written");
    write("NIFTY/years.json", "[2022,2023]");
    assert_eq!(of("one.parquet"), sha256_hex(b"all"));
    let both = ["first", "later"].map(|held| sha256_hex(held.as_bytes()));
    assert_eq!(of("NIFTY"), sha256_hex(both.concat().as_bytes()));
    let why = past_sha256(&root.path().join("none")).unwrap_err();
    assert!(why.contains("none"), "{why}");
}
