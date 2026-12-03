use super::conditions::condition;
use super::leg_risk::{Row, bare};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::json;
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const WEDNESDAY: Date = date!(2026 - 10 - 28);
const FRIDAY: Date = date!(2026 - 10 - 23);
const TUESDAY: Date = date!(2026 - 10 - 27);
const WINDOW: [&str; 2] = ["09:20:00", "14:20:00"];

fn drawn_earlier(kind: &str, days: Option<i64>) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        let mut entry = json!({
            "type": "range_breakout", "kind": kind, "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 2_250 },
            "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
        if let Some(days) = days {
            entry["range_days"] = json!(days);
        }
        doc["entry"] = entry;
    })
}

fn ran(bench: &Bench, document: &Document, from: Date, to: Date) -> (Vec<Row>, Vec<Event>) {
    let (folder, summary) = bench.run(document, fields(from, to));
    summary.unwrap();
    let path: &Path = folder.path();
    let fills: Vec<Fill> = read_table(&path.join(FILLS_FILE)).unwrap();
    let rows = fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect();
    (rows, read_table(&path.join(EVENTS_FILE)).unwrap())
}

fn dates_of(events: &[Event], kind: &str) -> Vec<Date> {
    events
        .iter()
        .filter(|event| event.kind == kind)
        .map(|event| event.date)
        .collect()
}

fn on(day: Date, rows: &[Row]) -> Vec<Row> {
    let start = unix_second(day, Time::MIDNIGHT) as i64 * 1000;
    let end = start + 86_400_000;
    let within = rows.iter().filter(|row| start <= row.0 && row.0 < end);
    within.copied().collect()
}

fn entries(rows: &[Row]) -> Vec<i64> {
    let entered = rows.iter().filter(|row| row.5 == FillReason::Entry);
    entered.map(|row| row.1).collect()
}

#[test]
fn a_run_s_first_day_has_the_range_a_longer_run_gives_that_day() {
    let bench = Bench::examples();
    for document in [
        drawn_earlier("btst", None),
        drawn_earlier("positional", Some(2)),
    ] {
        let (alone, _) = ran(&bench, &document, WEDNESDAY, WEDNESDAY);
        let (longer, _) = ran(&bench, &document, FRIDAY, WEDNESDAY);
        assert!(!alone.is_empty());
        assert_eq!(alone, on(WEDNESDAY, &longer));
    }
}

#[test]
fn a_gap_day_in_the_window_before_a_run_s_first_day_leaves_its_range_unknown() {
    for document in [
        drawn_earlier("btst", None),
        drawn_earlier("positional", Some(2)),
    ] {
        let (_, gapped) = ran(&Bench::holds("missing"), &document, TUESDAY, TUESDAY);
        assert_eq!(dates_of(&gapped, "range_unknown"), [TUESDAY]);
        let (_, whole) = ran(&Bench::holds("steady"), &document, TUESDAY, TUESDAY);
        assert_eq!(dates_of(&whole, "range_unknown"), [] as [Date; 0]);
    }
}

#[test]
fn a_pivot_on_a_run_s_first_day_is_unknown_when_the_archive_s_day_before_is_a_gap() {
    let pivot = "pivot(spot, \"classic\").p > 0 and time >= 09:20:00";
    let document = condition(WINDOW, pivot, 1, &[], |_| {});
    let at = unix_second(TUESDAY, time!(09:20)) as i64 * 1000;
    let (whole, _) = ran(&Bench::holds("steady"), &document, TUESDAY, TUESDAY);
    assert_eq!(entries(&whole), [at, at]);
    let (gapped, _) = ran(&Bench::holds("missing"), &document, TUESDAY, TUESDAY);
    assert_eq!(entries(&gapped), [] as [i64; 0]);
}

#[test]
fn bars_restart_warmed_after_a_no_data_day_as_a_run_starting_there_would() {
    let long = "sma(bar(spot, \"1m\").close, 30) > 0 and time >= 09:20:00";
    let document = condition(WINDOW, long, 1, &[], |_| {});
    let missing = Bench::holds("missing");
    let (rows, events) = ran(&missing, &document, FRIDAY, TUESDAY);
    let (alone_rows, alone_events) = ran(&missing, &document, TUESDAY, TUESDAY);
    let short = |events: &[Event], day: Date| -> Vec<Event> {
        let warm = events.iter().filter(|event| event.kind == "warm_up_short");
        warm.filter(|event| event.date == day).cloned().collect()
    };
    assert_eq!(dates_of(&events, "warm_up_short"), [FRIDAY, TUESDAY]);
    assert_eq!(short(&events, TUESDAY), short(&alone_events, TUESDAY));
    assert_eq!(on(TUESDAY, &rows), alone_rows);
    let (_, steady) = ran(&Bench::holds("steady"), &document, FRIDAY, TUESDAY);
    assert_eq!(dates_of(&steady, "warm_up_short"), [FRIDAY]);
}
