use super::*;
use crate::cli_whatif::{ExamArgs, Folders, MeasureArgs};
use serde_json::{Value, json};
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::lock::Question;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const COMMIT: &str = "26f8afb0c1d2";

fn what_if() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/WHATIF")
}

fn small() -> Least {
    Least {
        clock_days: LeastDays {
            usual: 3,
            auctions: 3,
        },
        numbers: Numbers {
            start_every: 3_720,
            least_days: 1,
            redraws: 20,
            nodes: (-4..=8).map(|step| f64::from(step) / 2.0).collect(),
            levels: vec![-1.0, 0.0, 1.0, 2.0, 3.0],
            growths: vec![-0.5, 0.0, 0.5],
        },
    }
}

fn admin(from: &str) -> Value {
    let session = |id: u64, segment: &str| {
        json!({"id": id, "exchange": "NSE", "segment": segment, "open": "09:15:00",
               "close": "15:30:00", "expiring_index_close": null, "effective_from": from})
    };
    json!({
        "market_sessions": [session(1, "cm"), session(2, "fo")],
        "risk_free_rates": [{"id": 1, "effective_from": "2010-01-01", "rate_ppb": 60_000_000}],
        "market_events": [
            {"id": 1, "date": "2021-01-06", "kind": "budget", "underlying": null},
            {"id": 2, "date": "2021-01-05", "kind": "results", "underlying": "INFY"}]
    })
}

struct Place {
    held: TempDir,
}

impl Place {
    fn new() -> Self {
        let held = tempfile::tempdir().unwrap();
        let place = Self { held };
        place.write_admin("2010-01-01");
        place
    }

    fn write_admin(&self, from: &str) {
        fs::write(self.path("admin.json"), admin(from).to_string()).unwrap();
    }

    fn path(&self, name: &str) -> PathBuf {
        self.held.path().join(name)
    }

    fn folders(&self, out: &str, threads: usize) -> Folders {
        Folders {
            candles: what_if(),
            admin: self.path("admin.json"),
            out: self.path(out),
            commit: COMMIT.to_string(),
            threads,
        }
    }

    fn measure(&self, out: &str, threads: usize, choose: bool) -> (u8, Value) {
        ran(&WhatIfArgs::Measure(MeasureArgs {
            folders: self.folders(out, threads),
            underlying: Index::Nifty,
            choose,
            without_settled: true,
        }))
    }

    fn exam(&self, question: Question, open: bool) -> (u8, Value) {
        ran(&WhatIfArgs::Exam(ExamArgs {
            folders: self.folders("exam", 1),
            question,
            rule: self.path("chosen/rule.json"),
            open,
        }))
    }

    fn listed(&self, folder: &str) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.path(folder))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn json(&self, file: &str) -> Value {
        serde_json::from_slice(&fs::read(self.path(file)).unwrap()).unwrap()
    }
}

fn ran(args: &WhatIfArgs) -> (u8, Value) {
    let mut out = Vec::new();
    let code = run_with(args, &small(), &mut out);
    (code, serde_json::from_slice(&out).unwrap_or(Value::Null))
}

#[test]
fn a_measuring_writes_its_report_and_its_days_and_ends_well_whatever_the_marks_say() {
    let place = Place::new();
    let (code, said) = place.measure("measured", 1, false);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        place.listed("measured"),
        ["days.csv", "measure.json", "nights.csv", "own.csv"]
    );
    let report = place.json("measured/measure.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["underlying"], "NIFTY");
    assert_eq!(report["settled_options"], "left_out");
    assert_eq!(report["marks_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(report["inputs"]["files"], 37);
    assert_eq!(
        (&report["days"]["judged"], &report["days"]["tested"]),
        (&json!(7), &json!(4))
    );
    assert_eq!(report["clock"]["days"], 13);
    assert_eq!(report["clock"]["left_out"][0]["reason"], "no_vix");
    assert_eq!(report["marks"]["all_passed"], false);
    let budget: Vec<&Value> = report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["by"] == "event")
        .collect();
    assert!(!budget.is_empty());
    assert!(budget.iter().all(|row| row["of"] == "budget"));
    let days = fs::read_to_string(place.path("measured/days.csv")).unwrap();
    assert!(days.contains("\n2025-01-02,0,"), "{days}");
    let nights = fs::read_to_string(place.path("measured/nights.csv")).unwrap();
    let nights: Vec<&str> = nights.lines().skip(1).map(|line| &line[..21]).collect();
    assert_eq!(
        nights,
        [
            "2020-12-29,2020-12-30",
            "2020-12-30,2020-12-31",
            "2021-01-05,2021-01-06",
            "2021-01-06,2021-01-07",
        ]
    );
    assert_eq!(said["judged"], 7);
    assert_eq!(said["marks"]["A1"], report["marks"]["each"][0]["passed"]);
}

#[test]
fn one_thread_and_three_write_the_same_bytes() {
    let place = Place::new();
    assert_eq!(place.measure("one", 1, true).0, 0);
    assert_eq!(place.measure("three", 3, true).0, 0);
    let names = place.listed("one");
    assert_eq!(
        names,
        [
            "days.csv",
            "measure.json",
            "nights.csv",
            "own.csv",
            "rule.json"
        ]
    );
    for name in names {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("one") == read("three"), "{name}");
    }
}

#[test]
fn a_finished_folder_is_never_written_over() {
    let place = Place::new();
    assert_eq!(place.measure("measured", 1, false).0, 0);
    let before = fs::read(place.path("measured/measure.json")).unwrap();
    assert_eq!(place.measure("measured", 1, true).0, 1);
    assert_eq!(
        place.listed("measured"),
        ["days.csv", "measure.json", "nights.csv", "own.csv"]
    );
    assert_eq!(
        fs::read(place.path("measured/measure.json")).unwrap(),
        before
    );
}

#[test]
fn without_index_hours_no_day_is_judged_and_nothing_is_written() {
    let place = Place::new();
    place.write_admin("2024-10-01");
    let (code, said) = place.measure("measured", 1, false);
    assert_eq!((code, said), (1, Value::Null));
    assert!(!place.path("measured").exists());
}

fn passing(place: &Place) {
    assert_eq!(place.measure("chosen", 1, true).0, 0);
    let path = place.path("chosen/rule.json");
    let mut rule = ssp_core::whatif::rule::ChosenRule::read(&path).unwrap();
    assert!(!rule.marks_passed);
    rule.marks_passed = true;
    rule.write(&path).unwrap();
}

#[test]
fn an_exam_says_what_it_would_judge_and_opens_nothing_until_told() {
    let place = Place::new();
    passing(&place);
    let (code, said) = place.exam(Question::Rule2024, false);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        said,
        json!({"question": "rule_2024", "opened": false, "days": 2, "ready": 1,
               "not_ready": [{"reason": "no_vix", "days": 1,
                              "first": "2024-01-03", "last": "2024-01-03"}]})
    );
    assert!(!place.path("exam").exists());
    assert_eq!(place.listed("chosen").len(), 5);
    let (code, said) = place.exam(Question::Rule2024, true);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("exam"), ["days.csv", "exam.json"]);
    let report = place.json("exam/exam.json");
    assert_eq!(report["question"], "rule_2024");
    assert_eq!(report["days"]["judged"], 1);
    assert_eq!(report["marks"]["each"].as_array().unwrap().len(), 7);
    let openings = place.json("chosen/openings.json");
    assert_eq!(openings[0]["question"], "rule_2024");
    assert_eq!(openings[0]["commit"], COMMIT);
    let (code, _) = place.exam(Question::Rule2024, true);
    assert_eq!(code, 1, "a question is opened once");
    assert_eq!(place.json("chosen/openings.json"), openings);
}

#[test]
fn an_exam_is_refused_before_anything_is_opened() {
    let place = Place::new();
    let unopened = |place: &Place| {
        assert_eq!(place.exam(Question::Rule2024, true).0, 1);
        assert!(!place.path("chosen/openings.json").exists());
        assert!(!place.path("exam").exists());
    };
    unopened(&place);
    assert_eq!(place.measure("chosen", 1, true).0, 0);
    unopened(&place);
    let path = place.path("chosen/rule.json");
    let rule = ssp_core::whatif::rule::ChosenRule::read(&path).unwrap();
    let refit = |change: &dyn Fn(&mut ssp_core::whatif::rule::ChosenRule)| {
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
    assert_eq!(place.exam(Question::Rule2024, true).0, 1);
    assert!(!place.path("chosen/openings.json").exists());
    fs::remove_dir(place.path("exam")).unwrap();
    assert_eq!(place.exam(Question::Rule2024, true).0, 0);
}

#[test]
fn sensex_without_a_day_opens_nothing() {
    let place = Place::new();
    passing(&place);
    let (code, said) = place.exam(Question::RuleSensex, true);
    assert_eq!((code, said["ready"].as_u64()), (1, Some(0)));
    assert!(!place.path("chosen/openings.json").exists());
}
