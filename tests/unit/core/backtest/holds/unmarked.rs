use super::support::{FIRST, LAST, NEXT};
use super::support::{btst, document, gross, simulate};
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::backtest::input::Extras;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields};
use crate::backtest::trials::{Trial, run_trials};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::results::view::ViewDay;
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::{Date, Time};

pub(super) const RISEN: i64 = 11_000;
pub(super) const HIGHER: i64 = 11_500;
pub(super) const ENTERED: i64 = -10 * LOT;

pub(super) fn held(exit_dte: i16, change: impl FnOnce(&mut Value)) -> Document {
    let kind = json!({
        "type": "positional", "entry_dte": 6, "exit_dte": exit_dte, "exit_at": "09:16:00"
    });
    document(kind, |doc| {
        doc["timing"]["entry"] = json!({ "at": "09:20:00" });
        change(doc);
    })
}

pub(super) fn levels(gone: &'static [Date]) -> impl Fn(Date, Time) -> Priced {
    move |date, _| Priced {
        call: match date {
            _ if gone.contains(&date) => None,
            _ if date <= DAYS[1] => Some(LTP),
            _ if date == DAYS[2] => Some(RISEN),
            _ => Some(HIGHER),
        },
        ..QUIET
    }
}

pub(super) fn change(from: i64, to: i64) -> Option<i64> {
    Some((from - to) * LOT)
}

pub(super) fn statuses(out: &Simulated) -> Vec<DayStatus> {
    out.days.iter().map(|day| day.status).collect()
}

pub(super) fn why(out: &Simulated, date: Date) -> String {
    let found = out.left_out.iter().find(|left| left.date == date);
    found.expect("a day left out by name").detail.clone()
}

pub(super) const LOST: DayStatus = DayStatus::NoData;
pub(super) const TRADED: DayStatus = DayStatus::Traded;

#[test]
fn a_held_day_with_no_price_of_its_leg_is_left_out_by_name_and_the_next_one_counts_from_the_last() {
    let bench = bench_of(&DAYS[..4], levels(&DAYS_GONE[..1]));
    let document = held(1, |_| {});
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    let left = change(RISEN, HIGHER + 10);
    assert_eq!(gross(&out), [Some(ENTERED), None, change(LTP, RISEN), left]);
    assert_eq!(statuses(&out), [TRADED, LOST, TRADED, TRADED]);
    assert!(out.days[1].is_lost());
    assert_eq!(
        agreed_total(&out, &document),
        out.trades[0].gross_pnl.unwrap()
    );
    assert!(out.equity.iter().all(|point| point.date != DAYS[1]));
    assert!(out.path.iter().all(|stretch| stretch.date != DAYS[1]));
    assert_eq!(
        why(&out, DAYS[1]),
        "no price that day for a position held over it, its gain or loss is counted on 2026-10-30"
    );
    assert_eq!(out.left_out.len(), 1);
}

pub(super) const DAYS_GONE: [Date; 2] = [DAYS[1], DAYS[2]];

#[test]
fn two_held_days_with_no_price_are_both_left_out_and_the_day_after_them_counts_from_the_last() {
    let bench = bench_of(&DAYS[..5], levels(&DAYS_GONE));
    let document = held(0, |_| {});
    let out = ran(&bench, &document, DAYS[0], DAYS[4]);
    let expected = [
        Some(ENTERED),
        None,
        None,
        change(LTP, HIGHER),
        change(HIGHER, HIGHER + 10),
    ];
    assert_eq!(gross(&out), expected);
    assert_eq!(statuses(&out), [TRADED, LOST, LOST, TRADED, TRADED]);
    assert_eq!(why(&out, DAYS[1]), why(&out, DAYS[2]));
    assert!(why(&out, DAYS[1]).ends_with("counted on 2026-11-02"));
    agreed_total(&out, &document);
}

#[test]
fn a_session_missing_while_a_position_is_held_is_in_the_next_day_s_change_and_says_so() {
    let out = simulate("missing", &btst(), FIRST, LAST);
    let whole = out.trades[0].gross_pnl.unwrap();
    assert_eq!(out.days[1].status, LOST);
    assert!(!out.days[1].is_lost());
    assert_eq!(gross(&out), [Some(65_000), None, Some(whole - 65_000)]);
    assert_eq!(out.left_out.len(), 1);
    let named = why(&out, NEXT);
    let held = "; a position was held over it, its gain or loss is counted on 2026-10-27";
    assert!(named.ends_with(held) && named.len() > held.len(), "{named}");
}

#[test]
fn a_run_with_such_a_day_knows_its_totals_and_so_does_its_view_and_its_trial() {
    let idle = bench_of(&DAYS[..4], levels(&DAYS_GONE[..1]));
    knows_its_totals(&idle, DAYS[1]);
    let entered = bench_of(&DAYS[..4], |date, clock| Priced {
        call: levels(&[])(date, clock).call,
        ..untraded_on(DAYS[0])(date, clock)
    });
    knows_its_totals(&entered, DAYS[0]);
}

fn knows_its_totals(bench: &Bench, lost: Date) {
    let document = held(1, |_| {});
    let asked = fields(DAYS[0], DAYS[3]);
    let (folder, summary) = bench.run(&document, asked);
    let summary = summary.unwrap();
    assert!(summary.metrics.net_pnl.value.is_some());
    assert_eq!((summary.days_total, summary.days_traded), (4, 3));
    let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
    let left_out = record.left_out.iter();
    let named: Vec<(Date, &str)> = left_out.map(|out| (out.date, &*out.status)).collect();
    assert_eq!(named, [(lost, "no_data")]);
    assert_eq!(record.left_out_cycles, None);
    let view = folder.path().join("analysis/base/view").join(DAILY_FILE);
    let view: Vec<ViewDay> = read_table(&view).unwrap();
    let raw: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    for (viewed, row) in view.iter().zip(&raw) {
        assert_eq!(
            (viewed.day.status, viewed.day.net_pnl),
            (row.status, row.net_pnl)
        );
    }
    let (own, scratch) = (tempdir().unwrap(), tempdir().unwrap());
    let trials = [Trial {
        values: &ParamValues::new(),
        folder: own.path(),
    }];
    let catalogue = bench.catalogue(&asked);
    let input = bench.input(&document, asked, &catalogue, scratch.path());
    let quiet = AtomicBool::new(false);
    let mut found = None;
    let mut done = |_: usize, summary: &crate::backtest::input::RunSummary| {
        found = Some(summary.metrics.clone());
    };
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut done,
        &quiet,
    )
    .unwrap();
    assert_eq!(found.unwrap(), summary.metrics);
    for file in ["daily.parquet", "path.parquet", "trades.parquet"] {
        let bytes = |at: &tempfile::TempDir| std::fs::read(at.path().join(file)).unwrap();
        assert_eq!(bytes(&own), bytes(&folder), "{file}");
    }
}

fn as_before(bench: &Bench, document: &Document, to: Date) -> Simulated {
    let out = ran(bench, document, DAYS[0], to);
    assert_eq!(gross(&out)[1..3], [None, None]);
    assert_eq!(statuses(&out)[1..3], [TRADED, TRADED]);
    assert!(out.left_out.is_empty());
    out
}

#[test]
fn a_position_the_range_ends_with_keeps_its_unknown_days_as_they_were() {
    let bench = bench_of(&DAYS[..4], levels(&DAYS_GONE[..1]));
    let out = as_before(&bench, &held(0, |_| {}), DAYS[3]);
    assert_eq!(said(&out, "holding_unclosed").len(), 1);
}

#[test]
fn a_position_whose_exit_never_had_a_price_is_left_out_whole_as_before() {
    let bench = bench_of(&DAYS[..4], |date, clock| Priced {
        call: match date == DAYS[3] {
            true => None,
            false => levels(&DAYS_GONE[..1])(date, clock).call,
        },
        ..QUIET
    });
    let document = held(1, |_| {});
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    assert_eq!(statuses(&out), [LOST; 4]);
    assert_eq!(left_out(&out, &document).len(), 1);
    assert!(out.left_out.is_empty());
}

pub(super) fn without_the_second_session(priced: impl Fn(Date, Time) -> Priced) -> Bench {
    let bench = bench_of(&DAYS[..4], priced);
    let file = |index: &str| {
        let folder = bench.archive.join("INDICES").join(index);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join(format!("{}.bin.zst", DAYS[1]))
    };
    std::fs::rename(file("NIFTY"), file("BANKNIFTY")).unwrap();
    bench
}

#[test]
fn a_position_entered_the_day_the_bridged_one_leaves_reads_as_any_other() {
    let document = entered_again_on_the_exit_day();
    let first = change(LTP, RISEN + 10).unwrap();
    let whole = without_the_second_session(levels(&[]));
    let whole = ran(&whole, &document, DAYS[0], DAYS[3]);
    assert_eq!(statuses(&whole), [TRADED, LOST, TRADED, TRADED]);
    let last = change(RISEN, HIGHER + 10);
    let expected = [Some(ENTERED), None, Some(first + ENTERED), last];
    assert_eq!(gross(&whole), expected);
    agreed_total(&whole, &document);
    let spoiled = without_the_second_session(levels(&DAYS[3..]));
    let spoiled = ran(&spoiled, &document, DAYS[0], DAYS[3]);
    assert_eq!(statuses(&spoiled), [TRADED, LOST, TRADED, LOST]);
    assert_eq!(gross(&spoiled), [Some(ENTERED), None, Some(first), None]);
    assert_eq!(left_out(&spoiled, &document).len(), 1);
    agreed_total(&spoiled, &document);
}

pub(super) fn untraded_on(day: Date) -> impl Fn(Date, Time) -> Priced {
    move |date, clock| Priced {
        volume: match date == day {
            true => 0,
            false => QUIET.volume,
        },
        ..levels(&DAYS_GONE[..1])(date, clock)
    }
}

pub(super) fn overnight_again(but_on: &[Date]) -> Document {
    let dates: Vec<String> = but_on.iter().map(Date::to_string).collect();
    overnight("10:00:00", "09:16:00", |doc| {
        doc["overall_risk"] = Value::Null;
        doc["filters"]["excluded_dates"] = json!(dates);
    })
}

fn entered_again_on_the_exit_day() -> Document {
    overnight_again(&DAYS[3..4])
}

#[test]
fn a_day_before_one_whose_own_gain_is_unknown_is_not_said_to_be_counted_on_it() {
    let bench = without_the_second_session(untraded_on(DAYS[2]));
    let out = ran(&bench, &entered_again_on_the_exit_day(), DAYS[0], DAYS[3]);
    assert_eq!(out.trades.len(), 2);
    assert_eq!(gross(&out), [Some(ENTERED), None, None, None]);
    assert_eq!(statuses(&out), [TRADED, LOST, TRADED, TRADED]);
    assert!(
        !why(&out, DAYS[1]).contains("counted"),
        "{:?}",
        out.left_out
    );
}

#[test]
fn the_same_day_counts_it_once_the_later_position_it_did_not_know_is_left_out() {
    let document = entered_again_on_the_exit_day();
    let bench = without_the_second_session(|date, clock| Priced {
        call: levels(&DAYS[3..])(date, clock).call,
        ..untraded_on(DAYS[2])(date, clock)
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    assert_eq!(left_out(&out, &document).len(), 1);
    let exited = change(LTP, RISEN + 10);
    assert_eq!(gross(&out), [Some(ENTERED), None, exited, None]);
    assert_eq!(statuses(&out), [TRADED, LOST, TRADED, LOST]);
    assert!(why(&out, DAYS[1]).ends_with("counted on 2026-10-30"));
    agreed_total(&out, &document);
}
