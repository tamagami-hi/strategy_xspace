use super::*;
use crate::cli_whatif::{ExamArgs, Folders, MeasureArgs, SpreadsArgs};
use serde_json::{Value, json};
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::lock::Question;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[path = "../core/whatif/quoted.rs"]
mod quoted;
#[path = "whatif_archive.rs"]
mod whatif_archive;

const COMMIT: &str = "26f8afb0c1d2";

fn what_if() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/WHATIF")
}

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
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

fn index_days() -> Vec<Date> {
    let calendar = ssp_core::candles::calendar::index_days(&what_if(), "NIFTY").unwrap();
    calendar.days.iter().map(|day| day.date).collect()
}

fn shut() -> Vec<Value> {
    let held = index_days();
    let every = std::iter::successors(held.first().copied(), |date| date.next_day());
    let within = every.take_while(|date| held.last().is_some_and(|last| date < last));
    let shut = within.filter(|date| !held.contains(date));
    shut.map(|date| json!({"id": 1, "date": date.to_string(), "exchange": "NSE"}))
        .collect()
}

fn admin(from: &str) -> Value {
    let session = |id: u64, segment: &str, close: &str, from: &str| {
        json!({"id": id, "exchange": "NSE", "segment": segment, "open": "09:15:00",
               "close": close, "expiring_index_close": null, "effective_from": from})
    };
    json!({
        "market_sessions": [
            session(1, "cm", "15:30:00", from),
            session(2, "fo", "15:30:00", from),
            session(3, "cm", "15:15:00", "2026-08-03"),
            session(4, "fo", "15:40:00", "2026-08-03")],
        "risk_free_rates": [{"id": 1, "effective_from": "2010-01-01", "rate_ppb": 60_000_000}],
        "exchange_holidays": shut(),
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
        self.exam_over(question, archive(), open)
    }

    fn exam_over(&self, question: Question, quotes: PathBuf, open: bool) -> (u8, Value) {
        ran(&WhatIfArgs::Exam(ExamArgs {
            folders: self.folders("exam", 1),
            question,
            rule: self.path("chosen/rule.json"),
            archive: (question == Question::RuleQuotes).then_some(quotes),
            open,
        }))
    }

    fn spreads(&self, out: &str, threads: usize) -> (u8, Value) {
        ran(&WhatIfArgs::Spreads(SpreadsArgs {
            folders: self.folders(out, threads),
            archive: archive(),
            underlying: Index::Nifty,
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
        [
            "days.csv",
            "gaps.csv",
            "measure.json",
            "nights.csv",
            "own.csv"
        ]
    );
    let report = place.json("measured/measure.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["underlying"], "NIFTY");
    assert_eq!(report["settled_options"], "left_out");
    assert_eq!(report["marks_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(report["inputs"]["files"], 43);
    assert_eq!(
        (&report["days"]["judged"], &report["days"]["tested"]),
        (&json!(7), &json!(4))
    );
    assert_eq!(report["clock"]["days"], 16);
    let clock = report["clock"]["left_out"].as_array().unwrap();
    let clock: Vec<&Value> = clock.iter().map(|row| &row["reason"]).collect();
    assert_eq!(clock, ["evening_not_held", "no_vix"]);
    assert_eq!(report["clock"]["nights_left_out"], json!([]));
    assert_eq!(report["files_skipped"], json!({}));
    assert_eq!(
        report["left_out"],
        json!([{"reason": "day_not_held", "days": 3,
                "first": "2021-01-01", "last": "2025-01-01",
                "dates": ["2021-01-01", "2021-01-04", "2025-01-01"]}]),
        "three days hold the index alone"
    );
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
fn every_file_says_which_build_and_which_admin_rows_made_it() {
    let place = Place::new();
    passing(&place);
    let rows = ssp_core::whatif::lock::sha256_hex(&fs::read(place.path("admin.json")).unwrap());
    assert_eq!(place.spreads("spreads", 1).0, 0);
    assert_eq!(place.exam(Question::Rule2024, true).0, 0);
    for file in [
        "chosen/measure.json",
        "spreads/spreads.json",
        "exam/exam.json",
    ] {
        let report = place.json(file);
        assert_eq!(report["version"], env!("CARGO_PKG_VERSION"), "{file}");
        assert_eq!(report["inputs"]["admin_sha256"], *rows, "{file}");
        assert_eq!(report["clock"]["days"], 16, "{file}");
        assert_eq!(report["clock"]["missed"], json!({}), "{file}");
        assert_eq!(report["files_skipped"], json!({}), "{file}");
    }
    let rule = &place.json("chosen/rule.json")["rule"];
    assert_eq!(rule["code_version"], env!("CARGO_PKG_VERSION"));
    let measured = place.json("chosen/measure.json");
    assert_eq!(rule["inputs"], measured["inputs"]);
    assert_eq!(
        place.json("exam/exam.json")["admin_rows_are_the_rule_s"],
        true
    );
    let mut dearer = admin("2010-01-01");
    dearer["risk_free_rates"][0]["rate_ppb"] = json!(90_000_000);
    fs::write(place.path("admin.json"), dearer.to_string()).unwrap();
    assert_eq!(place.measure("dearer", 1, false).0, 0);
    let dearer = place.json("dearer/measure.json");
    assert_ne!(dearer["errors"], measured["errors"]);
    assert_ne!(dearer["inputs"], measured["inputs"]);
    assert_eq!(dearer["inputs"]["sha256"], measured["inputs"]["sha256"]);
    let (_, said) = place.exam(Question::Rule2024, false);
    assert_eq!(said["admin_rows_are_the_rule_s"], false);
}

#[test]
fn a_folder_that_cannot_be_written_says_what_to_do() {
    let place = Place::new();
    let said = |folders: Folders| {
        let args = MeasureArgs {
            folders,
            underlying: Index::Nifty,
            choose: false,
            without_settled: true,
        };
        measured(&args, &small()).unwrap_err()
    };
    let gone = Folders {
        candles: PathBuf::from("/no/such/candles"),
        ..place.folders("gone", 1)
    };
    assert_eq!(said(gone), "--candles names no folder: /no/such/candles");
    let partial = place.path(".cut.partial");
    fs::create_dir(&partial).unwrap();
    let cut = said(place.folders("cut", 1));
    assert!(cut.contains(&partial.display().to_string()), "{cut}");
    assert!(cut.contains("remove it once no run is writing"), "{cut}");
    let candles = what_if();
    for out in ["new", "new/deeper", "1MIN/CHAIN/../new"] {
        let inside = Folders {
            out: candles.join(out),
            ..place.folders("inside", 1)
        };
        let inside = said(inside);
        assert!(inside.contains("which is only read"), "{out}: {inside}");
    }
    assert!(!candles.join("new").exists());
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
            "gaps.csv",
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
        [
            "days.csv",
            "gaps.csv",
            "measure.json",
            "nights.csv",
            "own.csv"
        ]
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
        json!({"question": "rule_2024", "opened": false, "days": 3, "ready": 1,
               "admin_rows_are_the_rule_s": true,
               "not_ready": [{"reason": "day_not_held", "days": 1, "dates": ["2024-01-02"],
                              "first": "2024-01-02", "last": "2024-01-02"},
                             {"reason": "no_vix", "days": 1, "dates": ["2024-01-03"],
                              "first": "2024-01-03", "last": "2024-01-03"}]})
    );
    assert!(!place.path("exam").exists());
    assert_eq!(place.listed("chosen").len(), 6);
    let (code, said) = place.exam(Question::Rule2024, true);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("exam"), ["days.csv", "exam.json", "gaps.csv"]);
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

#[test]
fn the_spreads_of_the_archive_s_days_are_written_with_what_was_left_out() {
    let place = Place::new();
    let (code, said) = place.spreads("spreads", 1);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("spreads"), ["spreads.csv", "spreads.json"]);
    let report = place.json("spreads/spreads.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["days"]["made"]["days"], 7);
    assert_eq!(report["days"]["made"]["days_with_0_or_1_left"], 3);
    assert_eq!(report["days"]["checked"]["days"], 0);
    assert_eq!(
        report["left_out"],
        json!([{"reason": "day_not_held", "days": 1, "dates": ["2026-10-27"],
                "first": "2026-10-27", "last": "2026-10-27"}])
    );
    assert_eq!(report["clock"]["days"], 16);
    assert_eq!(
        report["inputs"]["files"], 43,
        "the clock's index and VIX days, and seven days of quotes"
    );
    let made = &report["days"]["made"];
    assert_eq!((&made["minutes"], &made["quotes"]), (&json!(3), &json!(66)));
    assert_eq!(made["uncounted"], json!({"minute_no_index": 17}));
    let cells = report["cells"].as_array().unwrap();
    assert!(!cells.is_empty());
    let text = fs::read_to_string(place.path("spreads/spreads.csv")).unwrap();
    assert_eq!(text.lines().count(), cells.len() + 1);
    assert_eq!(
        (&said["days"], &said["cells"]),
        (&json!(7), &json!(cells.len()))
    );
    assert_eq!(place.spreads("three", 3).0, 0);
    for name in place.listed("spreads") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("spreads") == read("three"), "{name}");
    }
    assert_eq!(place.spreads("spreads", 1).0, 1, "it stands already");
}

#[test]
fn the_exam_against_bid_and_ask_reads_the_archive_s_days_and_gives_no_mark() {
    let place = Place::new();
    passing(&place);
    let (code, said) = place.exam(Question::RuleQuotes, false);
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        said,
        json!({"question": "rule_quotes", "opened": false, "days": 8, "ready": 5,
               "admin_rows_are_the_rule_s": true,
               "not_ready": [{"reason": "day_not_held", "days": 1, "dates": ["2026-10-27"],
                              "first": "2026-10-27", "last": "2026-10-27"},
                             {"reason": "no_vix", "days": 2,
                              "dates": ["2026-10-19", "2026-10-28"],
                              "first": "2026-10-19", "last": "2026-10-28"}]})
    );
    whatif_archive::a_whole_monday(&place.path("quotes"));
    let (code, said) = place.exam_over(Question::RuleQuotes, place.path("quotes"), true);
    assert_eq!(code, 0, "{said}");
    assert_eq!((&said["judged"], &said["marks"]), (&json!(1), &json!({})));
    let report = place.json("exam/exam.json");
    assert_eq!(report["marks"], Value::Null);
    assert_eq!(report["days"]["first"], "2026-10-26");
    assert_eq!(report["left_out"][0]["reason"], "no_vix");
    assert_eq!(report["widest_spread"], 0.10);
    let close = report["about_the_close"].as_str().unwrap();
    assert!(close.contains("same for every rule"), "{close}");
    assert!(report["missed"]["quote_wide"].as_u64() > Some(0));
    assert_eq!(
        place.json("chosen/openings.json")[0]["question"],
        "rule_quotes"
    );
}
