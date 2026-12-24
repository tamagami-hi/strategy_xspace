use super::support::{document, gross, ms};
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, fields};
use crate::backtest::trials::{Trial, run_trials};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::values::ParamValues;
use serde_json::json;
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
        [
            Some(marked),
            None,
            Some(marked),
            Some(exited + stopped_out(RISEN))
        ]
    );
    let statuses: Vec<DayStatus> = whole.days.iter().map(|day| day.status).collect();
    assert_eq!(
        statuses,
        [
            DayStatus::Traded,
            DayStatus::NoData,
            DayStatus::Traded,
            DayStatus::Traded
        ]
    );
    let lost = &whole.days[1];
    assert_eq!(
        (lost.spread_slippage, lost.charges, lost.net_pnl),
        (None, None, None)
    );
    assert!(lost.data_source.is_some() && lost.is_lost());
    assert_eq!(unpriced(&whole).len(), 1);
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
fn the_later_days_seconds_follow_the_last_known_mark_and_the_lost_day_keeps_none() {
    let (whole, after) = spoiled(&next_day());
    let marked = whole.days[0].gross_pnl.unwrap();
    assert!(whole.equity.iter().all(|point| point.date != DAYS[1]));
    assert!(whole.path.iter().all(|stretch| stretch.date != DAYS[1]));
    let later: Vec<(i64, i64, i64)> = whole
        .equity
        .iter()
        .filter(|point| point.date > DAYS[1])
        .map(|point| (point.ts, point.equity - marked, point.unrealised))
        .collect();
    let alone: Vec<(i64, i64, i64)> = after
        .equity
        .iter()
        .map(|point| (point.ts, point.equity, point.unrealised))
        .collect();
    assert!(!alone.is_empty());
    assert_eq!(later, alone);
    let ends = |out: &Simulated, less: i64| -> Vec<(i64, i64, i64, i64)> {
        let kept = out.path.iter().filter(|stretch| stretch.date > DAYS[1]);
        kept.map(|s| (s.from_ts, s.low - less, s.high - less, s.last - less))
            .collect()
    };
    assert_eq!(ends(&whole, marked), ends(&after, 0));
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
fn an_exit_its_expiry_settled_is_known_and_the_entry_it_kept_out_still_says_why() {
    let bench = bench_of(&DAYS[3..], |day, _| Priced {
        call: (day != DAYS[4]).then_some(LTP),
        ..QUIET
    });
    let out = ran(&bench, &next_day(), DAYS[3], DAYS[4]);
    assert_eq!(said(&out, "settlement").len(), 1);
    assert!(out.days.iter().all(|day| day.status == DayStatus::Traded));
    assert!(gross(&out).iter().all(Option::is_some));
    let missed = said(&out, "entry_missed");
    assert_eq!(missed.len(), 1);
    assert_eq!(missed[0].0, DAYS[4]);
    assert_eq!(missed[0].1["reason"], "exit_unfilled_at_close");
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

#[test]
fn a_sweep_s_trial_loses_the_days_its_own_run_loses() {
    let (bench, document) = off_the_axis_for_two_days();
    let fields = fields(DAYS[0], DAYS[4]);
    let (own, summary) = bench.run(&document, fields);
    let (folder, scratch) = (tempdir().unwrap(), tempdir().unwrap());
    let trials = [Trial {
        values: &ParamValues::new(),
        folder: folder.path(),
    }];
    let catalogue = bench.catalogue(&fields);
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    let mut found = None;
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, summary| found = Some(summary.metrics.clone()),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(found.unwrap(), summary.unwrap().metrics);
    for file in [
        "daily.parquet",
        "path.parquet",
        "analysis/base/view/daily.parquet",
    ] {
        let bytes = |folder: &TempDir| std::fs::read(folder.path().join(file)).unwrap();
        assert_eq!(bytes(&folder), bytes(&own), "{file}");
    }
}

#[test]
fn a_day_of_no_mark_before_the_unpriced_exit_belongs_to_the_same_cycle() {
    let (bench, document) = off_the_axis_for_two_days();
    let (folder, summary) = bench.run(&document, fields(DAYS[0], DAYS[4]));
    let summary = summary.unwrap();
    let raw: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let lost: Vec<Date> = raw
        .iter()
        .filter(|day| day.is_lost())
        .map(|day| day.date)
        .collect();
    assert_eq!(lost, DAYS[1..3]);
    assert_eq!((summary.days_total, summary.days_traded), (5, 1));
    assert_eq!(raw[3].gross_pnl, Some(0));
    assert!(summary.metrics.net_pnl.value.is_some());
}
