use super::support::{document, gross, ms};
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::backtest::input::{Extras, RunFields};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields};
use crate::backtest::trials::{Trial, run_trials};
use crate::metrics::report::Metrics;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::macros::time;
use time::{Date, Time};

const RISEN: i64 = 12_000;

fn stopped_out(price: i64) -> i64 {
    (LTP - 10 - (price + 10)) * LOT
}

fn priced(gone: Date, risen: Date) -> impl Fn(Date, Time) -> Priced {
    move |day, clock| Priced {
        call: match (day == gone, day == risen && clock >= time!(09:30)) {
            (true, _) => None,
            (_, true) => Some(RISEN),
            _ => Some(LTP),
        },
        ..QUIET
    }
}

fn next_day() -> Document {
    overnight("09:20:00", "09:16:00", |_| {})
}

fn spoiled(document: &Document) -> (Simulated, Simulated) {
    let bench = bench_of(&DAYS[..4], priced(DAYS[1], DAYS[3]));
    let whole = ran(&bench, document, DAYS[0], DAYS[3]);
    let after = ran(&bench, document, DAYS[2], DAYS[3]);
    (whole, after)
}

#[test]
fn a_held_exit_with_no_price_loses_its_own_day_and_the_next_cycle_is_known() {
    let (whole, _) = spoiled(&next_day());
    let marked = -10 * LOT;
    let exited = -10 * LOT;
    assert_eq!(
        gross(&whole),
        [None, None, Some(marked), Some(exited + stopped_out(RISEN))]
    );
    let statuses: Vec<DayStatus> = whole.days.iter().map(|day| day.status).collect();
    assert_eq!(
        statuses,
        [
            DayStatus::NoData,
            DayStatus::NoData,
            DayStatus::Traded,
            DayStatus::Traded
        ]
    );
    for lost in &whole.days[..2] {
        assert_eq!(
            (lost.spread_slippage, lost.charges, lost.net_pnl),
            (None, None, None)
        );
        assert!(lost.data_source.is_some() && lost.is_lost());
    }
    assert_eq!(unpriced(&whole).len(), 1);
    agreed_total(&whole, &next_day());
}

#[test]
fn the_overall_stop_of_the_cycle_after_an_unpriced_exit_fires_as_it_would_alone() {
    let (whole, after) = spoiled(&next_day());
    let stopped = |out: &Simulated| said(out, "overall_stop");
    let mtm = (LTP - 10 - RISEN) * LOT;
    assert_eq!(stopped(&whole), [(DAYS[3], json!({ "mtm_paise": mtm }))]);
    assert_eq!(stopped(&whole), stopped(&after));
    for day in &DAYS[2..4] {
        assert_eq!(seen_on(&whole, *day), seen_on(&after, *day));
    }
    assert_eq!(gross(&whole)[2..], gross(&after)[..]);
}

#[test]
fn the_seconds_a_spoiled_first_cycle_held_are_gone_and_the_later_ones_start_from_zero() {
    let (whole, after) = spoiled(&next_day());
    assert!(!after.equity.is_empty() && !after.path.is_empty());
    assert_eq!(whole.equity, after.equity);
    assert_eq!(whole.path, after.path);
}

#[test]
fn an_entry_missed_while_an_exit_waited_to_the_close_says_which_leg_held_it() {
    let (whole, _) = spoiled(&next_day());
    assert_eq!(
        said(&whole, "entry_missed"),
        [(
            DAYS[1],
            json!({ "within_seconds": 60, "reason": "exit_unfilled_at_close", "legs": ["ce_short"] })
        )]
    );
    let missed = whole
        .events
        .iter()
        .find(|event| event.kind == "entry_missed");
    assert_eq!(missed.unwrap().ts, ms(DAYS[1], time!(09:20)));
}

#[test]
fn an_entry_due_before_the_exit_was_missed_as_on_any_day_still_held() {
    let document = overnight("09:15:00", "09:20:00", |_| {});
    let bench = bench_of(&DAYS[..3], priced(DAYS[1], DAYS[4]));
    let spoiled = ran(&bench, &document, DAYS[0], DAYS[2]);
    let quiet = bench_of(&DAYS[..3], |_, _| QUIET);
    let quiet = ran(&quiet, &document, DAYS[0], DAYS[2]);
    let missed = said(&spoiled, "entry_missed");
    assert_eq!(missed, [(DAYS[1], json!({ "within_seconds": 60 }))]);
    assert_eq!(missed, said(&quiet, "entry_missed"));
}

#[test]
fn an_exit_that_finds_a_price_later_the_same_day_still_fills_there_and_nothing_is_lost() {
    let document = overnight("15:00:00", "09:16:00", |_| {});
    let bench = bench_of(&DAYS[..3], |day, clock| Priced {
        call: (day != DAYS[1] || clock >= time!(10:00)).then_some(LTP),
        ..QUIET
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[2]);
    let exit = out.fills.iter().find(|fill| !fill.opens).unwrap();
    assert_eq!(exit.ts, ms(DAYS[1], time!(10:00)));
    assert!(out.days.iter().all(|day| day.status == DayStatus::Traded));
    assert!(gross(&out)[..2].iter().all(Option::is_some));
    assert_eq!(said(&out, "entry_missed"), []);
    assert_eq!(seen_on(&out, DAYS[1]).len(), 2);
}

#[test]
fn an_exit_its_expiry_settled_is_known_and_the_run_says_nothing_new() {
    let bench = bench_of(&DAYS[3..], |day, _| Priced {
        call: (day != DAYS[4]).then_some(LTP),
        ..QUIET
    });
    let out = ran(&bench, &next_day(), DAYS[3], DAYS[4]);
    assert_eq!(said(&out, "settlement").len(), 1);
    assert!(out.days.iter().all(|day| day.status == DayStatus::Traded));
    assert!(gross(&out).iter().all(Option::is_some));
    for kind in ["entry_missed", "cycle_left_out"] {
        assert_eq!(said(&out, kind), []);
    }
}

#[test]
fn an_exit_valued_at_the_day_s_last_price_is_known_and_the_run_says_nothing_new() {
    let bench = bench_of(&DAYS[..3], |day, _| Priced {
        quoted: day != DAYS[1],
        ..QUIET
    });
    let document = overnight("09:20:00", "09:16:00", |doc| {
        doc["filters"]["excluded_dates"] = json!([DAYS[2].to_string()]);
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[2]);
    let unfilled = said(&out, "unfilled_at_close");
    assert_eq!(unfilled, [(DAYS[1], json!({ "valued": true }))]);
    assert!(out.trades.iter().all(|trade| trade.gross_pnl.is_some()));
    for kind in ["entry_missed", "cycle_left_out"] {
        assert_eq!(said(&out, kind), []);
    }
}

#[test]
fn a_run_whose_exits_are_all_priced_keeps_no_lost_day() {
    let bench = bench_of(&DAYS[..4], |_, _| QUIET);
    let out = ran(&bench, &next_day(), DAYS[0], DAYS[3]);
    assert!(out.days.iter().all(|day| day.status == DayStatus::Traded));
    assert_eq!(said(&out, "overall_risk_suspended"), []);
}

fn off_the_axis_for_two_days() -> (Bench, Document) {
    let document = document(
        json!({ "type": "positional", "entry_dte": 6, "exit_dte": 4, "exit_at": "09:16:00" }),
        |doc| doc["overall_risk"] = overall_stop(100_000),
    );
    let bench = bench_of(&DAYS, |day, _| Priced {
        call: (day == DAYS[0] || day > DAYS[2]).then_some(LTP),
        ..QUIET
    });
    (bench, document)
}

fn trial_of(
    bench: &Bench,
    document: &Document,
    fields: RunFields,
    embargo: Option<usize>,
) -> (TempDir, Metrics) {
    let (folder, scratch) = (tempdir().unwrap(), tempdir().unwrap());
    let trials = [Trial {
        values: &ParamValues::new(),
        folder: folder.path(),
    }];
    let catalogue = bench.catalogue(&fields);
    let input = bench.input(document, fields, &catalogue, scratch.path());
    let extras = Extras {
        embargo,
        ..Extras::default()
    };
    let mut found = None;
    run_trials(
        &input,
        &extras,
        &trials,
        1,
        &mut |_| {},
        &mut |_, summary| found = Some(summary.metrics.clone()),
        &AtomicBool::new(false),
    )
    .unwrap();
    (folder, found.unwrap())
}

#[test]
fn a_sweep_s_trial_leaves_out_what_its_own_run_leaves_out() {
    let (bench, document) = off_the_axis_for_two_days();
    let fields = fields(DAYS[0], DAYS[4]);
    let (own, summary) = bench.run(&document, fields);
    let (folder, metrics) = trial_of(&bench, &document, fields, None);
    assert_eq!(metrics, summary.unwrap().metrics);
    for file in [
        "daily.parquet",
        "path.parquet",
        "trades.parquet",
        "analysis/base/view/daily.parquet",
        "analysis/base/view/trades.parquet",
    ] {
        let bytes = |folder: &TempDir| std::fs::read(folder.path().join(file)).unwrap();
        assert_eq!(bytes(&folder), bytes(&own), "{file}");
    }
}

#[test]
fn a_walk_forward_window_drops_the_trade_past_its_end_and_leaves_the_spoiled_cycle_out() {
    let bench = bench_of(&WEEK, priced(WEEK[3], DAYS[4]));
    let document = overnight("09:20:00", "09:16:00", |doc| {
        doc["overall_risk"] = Value::Null
    });
    let window = fields(WEEK[0], WEEK[4]);
    let (whole, unpurged) = trial_of(&bench, &document, window, None);
    let (folder, metrics) = trial_of(&bench, &document, window, Some(1));
    assert_eq!(unpurged.net_pnl.value, None);
    assert_eq!(metrics.trades_dropped, Some(1));
    assert!(metrics.net_pnl.value.is_some() && metrics.win_rate.value.is_some());
    let record =
        |folder: &TempDir| -> RunRecord { read_json(&folder.path().join(RUN_FILE)).unwrap() };
    let entered = |folder: &TempDir| -> Vec<Date> {
        let cycles = record(folder).left_out_cycles.unwrap_or_default();
        cycles.iter().map(|cycle| cycle.entered).collect()
    };
    assert_eq!(entered(&whole), [WEEK[2]]);
    assert_eq!(entered(&folder), [WEEK[2]]);
}

#[test]
fn every_day_of_a_spoiled_cycle_is_lost_whether_it_was_marked_or_not() {
    let (bench, document) = off_the_axis_for_two_days();
    let (folder, summary) = bench.run(&document, fields(DAYS[0], DAYS[4]));
    let summary = summary.unwrap();
    let raw: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let lost: Vec<Date> = raw
        .iter()
        .filter(|day| day.is_lost())
        .map(|day| day.date)
        .collect();
    assert_eq!(lost, DAYS[..3]);
    assert_eq!((summary.days_total, summary.days_traded), (5, 0));
    assert_eq!(raw[3].gross_pnl, Some(0));
    assert!(summary.metrics.net_pnl.value.is_some());
}
