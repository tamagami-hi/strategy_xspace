use super::support::*;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields};
use crate::exchange::Exchange;
use crate::results::json::read_json;
use crate::spec::document::Document;
use crate::tables::{DayKind, HolidayRow};
use serde_json::json;
use std::collections::BTreeMap;
use time::macros::{date, time};

fn on_sessions(entry: i16, exit: i16, at: &str) -> Document {
    document(
        json!({ "type": "positional", "entry_dte": entry, "exit_dte": exit, "exit_at": at }),
        |doc| doc["dte_basis"] = json!("session"),
    )
}

fn covered() -> Bench {
    let mut bench = Bench::holds("steady");
    bench.holidays = vec![HolidayRow {
        date: date!(2026 - 01 - 26),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }];
    bench
}

#[test]
fn a_session_positional_enters_and_exits_on_the_sessions_its_dtes_name() {
    let out = covered().simulate(&on_sessions(2, 1, "09:16:00"), fields(FIRST, LAST), None);
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[0].date, FIRST);
    assert_eq!(out.fills[1].ts, ms(NEXT, time!(09:16:01)));
    assert_eq!(out.trades[0].dte, Some(4));
    let calendar = covered().simulate(&positional(2, 1, "09:16:00"), fields(FIRST, LAST), None);
    assert!(calendar.fills.is_empty());
}

#[test]
fn a_session_exit_dte_of_0_holds_to_the_expiry_session_as_calendar_0_does() {
    let session = covered().simulate(&on_sessions(2, 0, "09:25:00"), fields(FIRST, LAST), None);
    let calendar = covered().simulate(&positional(4, 0, "09:25:00"), fields(FIRST, LAST), None);
    assert_eq!(session.fills.len(), 2);
    assert_eq!(session.fills[1].date, LAST);
    assert_eq!(fills(&session), fills(&calendar));
}

#[test]
fn a_holiday_moves_a_session_exit_to_the_session_before_it() {
    let mut bench = Bench::holds("steady");
    bench.holidays = vec![HolidayRow {
        date: NEXT,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }];
    let out = bench.simulate(&on_sessions(1, 1, "09:25:00"), fields(FIRST, LAST), None);
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[1].ts, ms(FIRST, time!(09:25:01)));
    let refused = out
        .events
        .iter()
        .find(|event| event.kind == "entry_after_holding_exit");
    assert_eq!(refused.map(|event| event.date), Some(NEXT));
}

#[test]
fn a_session_positional_with_no_holiday_rows_never_enters() {
    let out =
        Bench::holds("steady").simulate(&on_sessions(2, 1, "09:16:00"), fields(FIRST, LAST), None);
    assert!(out.fills.is_empty());
    assert!(
        out.events
            .iter()
            .any(|event| event.kind == "session_dte_unknown")
    );
}

#[test]
fn run_json_counts_each_trade_s_sessions_and_the_trades_keep_calendar_dte() {
    let read = |document: &Document| {
        let (folder, ran) = covered().run(document, fields(FIRST, LAST));
        ran.unwrap();
        let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
        record.trade_session_dte
    };
    assert_eq!(
        read(&on_sessions(2, 1, "09:16:00")),
        Some(BTreeMap::from([(1, Some(2))]))
    );
    assert_eq!(read(&positional(4, 1, "09:16:00")), None);
}
