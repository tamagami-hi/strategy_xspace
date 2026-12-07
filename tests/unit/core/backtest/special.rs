use crate::adjust::view::run_settings;
use crate::backtest::holds::support::{self as hold, btst};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, edited, fields, session};
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::metrics::report::{METRICS_FILE, Metrics, NO_SPECIAL_SESSION};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::json::read_json;
use crate::results::settings::SpecialSessions;
use crate::results::table::read_table;
use crate::results::view::{VIEW_FILE, ViewDay, ViewRecord};
use crate::spec::document::Document;
use crate::tables::SessionRow;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use time::macros::{date, time};
use time::{Date, Time};

const MUHURAT: Date = date!(2026 - 10 - 26);
const NEXT: Date = date!(2026 - 10 - 28);
const SPECIAL_ID: i64 = 7;
const PREVIOUS_VIEW_KEYS: [&str; 10] = [
    "capital_paise",
    "gap_days",
    "kept_days",
    "removed_days",
    "risk_free_rates",
    "sessions_per_year",
    "settings",
    "ssp_core_version",
    "ssp_schema",
    "strategy",
];
const PREVIOUS_SETTINGS_KEYS: [&str; 7] = [
    "dte",
    "excluded_dates",
    "regimes",
    "slippage_pct_ppb",
    "slippage_scope",
    "vix",
    "weekdays",
];

fn muhurat() -> SessionRow {
    SessionRow {
        id: SPECIAL_ID,
        open: time!(11:40),
        on_date: Some(MUHURAT),
        ..session(SPECIAL_ID, Exchange::Nse, time!(14:00:02), MUHURAT)
    }
}

fn with_special() -> Bench {
    let mut bench = Bench::examples();
    bench.sessions.push(muhurat());
    bench
}

fn late_entry() -> Document {
    edited(|json| json["timing"]["entry"]["at"] = json!("11:42:00"))
}

fn base_view(folder: &Path) -> PathBuf {
    folder.join("analysis").join("base").join("view")
}

fn ran(bench: &Bench, choice: SpecialSessions) -> (tempfile::TempDir, RunRecord) {
    let mut asked = fields(MUHURAT, NEXT);
    asked.special_sessions = choice;
    let (folder, summary) = bench.run(&late_entry(), asked);
    summary.unwrap();
    let record = read_json(&folder.path().join(RUN_FILE)).unwrap();
    (folder, record)
}

fn at(date: Date, clock: Time) -> i64 {
    unix_second(date, clock) as i64 * 1000
}

fn decided_on(fills: &[Fill], date: Date) -> Vec<(i64, FillReason)> {
    fills
        .iter()
        .filter(|fill| fill.date == date)
        .map(|fill| (fill.decision_ts, fill.reason))
        .collect()
}

fn json_keys(path: &Path) -> Vec<String> {
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    value.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn a_run_over_a_special_session_trades_inside_its_hours_and_names_the_row() {
    let (folder, record) = ran(&with_special(), SpecialSessions::Include);
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let special_day = decided_on(&fills, MUHURAT);
    let (open, close) = (at(MUHURAT, time!(11:40)), at(MUHURAT, time!(14:00:02)));
    assert!(!special_day.is_empty());
    assert!(
        special_day
            .iter()
            .all(|(decided, _)| (open..=close).contains(decided)),
        "{special_day:?}"
    );
    let (regular, _) = ran(&Bench::examples(), SpecialSessions::Include);
    let regular_fills: Vec<Fill> = read_table(&regular.path().join(FILLS_FILE)).unwrap();
    let unspecial = decided_on(&regular_fills, MUHURAT);
    assert_eq!(special_day.first(), unspecial.first());
    assert_eq!(unspecial.last().unwrap().0, at(MUHURAT, time!(15:15)));
    assert_eq!(
        special_day.last().unwrap(),
        &(close - 1000, FillReason::TimeExit),
        "the time exit of 15:15 falls after the special close, so its last second squares off"
    );
    assert_eq!(record.special_days, Some(vec![MUHURAT]));
    assert_eq!(record.special_sessions, SpecialSessions::Include);
    assert_eq!(record.rows.special_sessions, BTreeSet::from([SPECIAL_ID]));
    assert_eq!(record.rows.sessions, BTreeSet::from([21]));
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(days[0].status, DayStatus::Traded);
}

#[test]
fn a_run_that_leaves_special_sessions_out_names_the_day_left_out_in_its_base_view() {
    let (folder, record) = ran(&with_special(), SpecialSessions::LeaveOut);
    let view = base_view(folder.path());
    let days: Vec<ViewDay> = read_table(&view.join(DAILY_FILE)).unwrap();
    let kept: Vec<(Date, bool, Option<&str>)> = days
        .iter()
        .map(|day| (day.day.date, day.kept, day.removed_by.as_deref()))
        .collect();
    assert_eq!(
        kept,
        [
            (MUHURAT, false, Some("special_sessions")),
            (NEXT, true, None)
        ]
    );
    let viewed: ViewRecord = read_json(&view.join(VIEW_FILE)).unwrap();
    assert_eq!(viewed.removed_days.get("special_sessions"), Some(&1));
    assert_eq!(viewed.kept_days, 1);
    assert_eq!(record.special_sessions, SpecialSessions::LeaveOut);
    assert_eq!(record.special_days, Some(vec![MUHURAT]));
}

#[test]
fn a_run_left_out_writes_the_view_the_previous_release_reads() {
    let (folder, _) = ran(&with_special(), SpecialSessions::LeaveOut);
    let view = base_view(folder.path()).join(VIEW_FILE);
    assert_eq!(json_keys(&view), PREVIOUS_VIEW_KEYS);
    let value: Value = serde_json::from_slice(&std::fs::read(&view).unwrap()).unwrap();
    let settings: Vec<&String> = value["settings"].as_object().unwrap().keys().collect();
    assert_eq!(settings, PREVIOUS_SETTINGS_KEYS);
    let run: Value =
        serde_json::from_slice(&std::fs::read(folder.path().join(RUN_FILE)).unwrap()).unwrap();
    assert_eq!(run["special_sessions"], json!("leave_out"));
    assert_eq!(run["special_days"], json!(["2026-10-26"]));
    assert_eq!(run["rows"]["special_sessions"], json!([SPECIAL_ID]));
}

#[test]
fn a_run_without_a_special_session_writes_no_new_key() {
    let (folder, record) = ran(&Bench::examples(), SpecialSessions::LeaveOut);
    let keys = json_keys(&folder.path().join(RUN_FILE));
    assert!(!keys.contains(&"special_days".to_string()), "{keys:?}");
    assert_eq!(record.special_days, None);
    let (included, _) = ran(&Bench::examples(), SpecialSessions::Include);
    let keys = json_keys(&included.path().join(RUN_FILE));
    assert!(!keys.contains(&"special_sessions".to_string()), "{keys:?}");
    let run: Value =
        serde_json::from_slice(&std::fs::read(included.path().join(RUN_FILE)).unwrap()).unwrap();
    assert!(run["rows"].get("special_sessions").is_none());
}

#[test]
fn a_leave_out_inside_the_run_stands_aside_on_the_special_day_alone() {
    let bench = with_special();
    let document = late_entry();
    let leave_out = run_settings(&document, SpecialSessions::LeaveOut);
    let range = fields(MUHURAT, NEXT);
    let inside = bench.simulate(&document, range, Some(&leave_out));
    let after = bench.simulate(&document, range, None);
    let statuses = |days: &[DailyRow]| -> Vec<(Date, DayStatus)> {
        days.iter().map(|day| (day.date, day.status)).collect()
    };
    assert_eq!(
        statuses(&inside.days),
        [(MUHURAT, DayStatus::Filtered), (NEXT, DayStatus::NoTrade)]
    );
    assert_eq!(statuses(&after.days)[0], (MUHURAT, DayStatus::Traded));
    assert!(decided_on(&inside.fills, MUHURAT).is_empty());
    assert_eq!(inside.special_days, BTreeSet::from([MUHURAT]));
    let include = run_settings(&document, SpecialSessions::Include);
    let kept = bench.simulate(&document, range, Some(&include));
    assert_eq!(statuses(&kept.days), statuses(&after.days));
}

#[test]
fn a_btst_run_that_leaves_special_sessions_out_stands_aside_on_the_special_day() {
    let mut bench = Bench::holds("steady");
    bench.sessions.push(SessionRow {
        on_date: Some(hold::FIRST),
        ..session(SPECIAL_ID, Exchange::Nse, time!(15:40), hold::FIRST)
    });
    let simulated = |choice: SpecialSessions| {
        let mut asked = fields(hold::FIRST, hold::NEXT);
        asked.special_sessions = choice;
        bench.simulate(&btst(), asked, None)
    };
    let left_out = simulated(SpecialSessions::LeaveOut);
    assert_eq!(left_out.days[0].date, hold::FIRST);
    assert_eq!(left_out.days[0].status, DayStatus::Filtered);
    assert!(decided_on(&left_out.fills, hold::FIRST).is_empty());
    let filters: Vec<Value> = left_out
        .events
        .iter()
        .filter(|event| event.date == hold::FIRST && event.kind == "skip_filter")
        .map(|event| serde_json::from_str::<Value>(&event.detail).unwrap()["filter"].clone())
        .collect();
    assert_eq!(filters, [json!("special_sessions")]);
    assert_eq!(left_out.special_days, BTreeSet::from([hold::FIRST]));
    let included = simulated(SpecialSessions::Include);
    assert_eq!(included.days[0].status, DayStatus::Traded);
    let entered = decided_on(&included.fills, hold::FIRST);
    assert_eq!(entered.first().map(|fill| fill.1), Some(FillReason::Entry));
}

#[test]
fn a_leave_out_view_that_removes_no_day_says_so_in_its_labels() {
    let labels = |bench: &Bench| {
        let (folder, _) = ran(bench, SpecialSessions::LeaveOut);
        let metrics: Metrics = read_json(&folder.path().join(METRICS_FILE)).unwrap();
        metrics.labels
    };
    let named = NO_SPECIAL_SESSION.to_string();
    assert!(labels(&Bench::examples()).contains(&named));
    assert!(!labels(&with_special()).contains(&named));
}
