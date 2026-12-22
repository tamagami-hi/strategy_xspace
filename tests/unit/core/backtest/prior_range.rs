use super::conditions::condition;
use super::leg_risk::{Row, bare};
use crate::backtest::days::{Keep, Wave, simulate_wave};
use crate::backtest::prior::same_range;
use crate::backtest::support::{Bench, fields, sessions};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::SessionRow;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
use time::{Date, Time};

const WEDNESDAY: Date = date!(2026 - 10 - 28);
const FRIDAY: Date = date!(2026 - 10 - 23);
const TUESDAY: Date = date!(2026 - 10 - 27);
const WINDOW: [&str; 2] = ["09:20:00", "14:20:00"];

fn drawn_earlier(kind: &str, days: Option<i64>) -> Document {
    drawn_with(kind, days, |_| {})
}

fn drawn_with(kind: &str, days: Option<i64>, edit: impl FnOnce(&mut Value)) -> Document {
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
        edit(&mut entry);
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

fn unresolved_on(day: Date, events: &[Event]) -> Vec<(i64, String)> {
    let kept = events
        .iter()
        .filter(|event| event.date == day && event.kind == "unresolved_leg");
    kept.map(|event| (event.ts, event.detail.clone())).collect()
}

fn entries(rows: &[Row]) -> Vec<i64> {
    let entered = rows.iter().filter(|row| row.5 == FillReason::Entry);
    entered.map(|row| row.1).collect()
}

#[test]
fn a_run_s_first_day_has_the_range_a_longer_run_gives_that_day() {
    let bench = Bench::examples();
    let off_axis = (
        unix_second(WEDNESDAY, time!(10:09:59)) as i64 * 1000,
        r#"{"reason":"atm_off_axis"}"#.to_string(),
    );
    for (document, fired) in [
        (drawn_earlier("btst", None), vec![]),
        (drawn_earlier("positional", Some(2)), vec![off_axis]),
    ] {
        let (alone, alone_events) = ran(&bench, &document, WEDNESDAY, WEDNESDAY);
        let (longer, longer_events) = ran(&bench, &document, FRIDAY, WEDNESDAY);
        assert_eq!(unresolved_on(WEDNESDAY, &alone_events), fired);
        assert_eq!(unresolved_on(WEDNESDAY, &longer_events), fired);
        assert_eq!(alone.is_empty(), !fired.is_empty());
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

#[test]
fn a_window_day_that_cannot_be_backtested_names_its_cause_in_an_event() {
    let mut bench = Bench::examples();
    let from_tuesday = sessions()
        .into_iter()
        .filter(|row| row.effective_from.year() == 2026);
    let from_tuesday = from_tuesday.map(|row| SessionRow {
        effective_from: TUESDAY,
        ..row
    });
    bench.sessions = from_tuesday.collect();
    let (_, events) = ran(&bench, &drawn_earlier("btst", None), WEDNESDAY, WEDNESDAY);
    let refused: Vec<(Date, Value)> = events
        .iter()
        .filter(|event| event.kind == "range_day_not_backtestable")
        .map(|event| (event.date, serde_json::from_str(&event.detail).unwrap()))
        .collect();
    assert_eq!(refused.len(), 1, "{events:?}");
    assert_eq!(refused[0].0, WEDNESDAY);
    assert_eq!(refused[0].1["date"], "2026-10-26");
    assert_eq!(refused[0].1["reasons"][0]["code"], "no_session");
    assert_eq!(dates_of(&events, "range_unknown"), [WEDNESDAY]);
}

#[test]
fn trials_share_a_window_day_only_when_their_ranges_are_drawn_alike() {
    let base = drawn_earlier("positional", Some(2));
    let buffered = drawn_with("positional", Some(2), |entry| {
        entry["buffer"]["value_paise"] = json!(4_000);
    });
    let longer = drawn_with("positional", Some(2), |entry| {
        entry["range_end"] = json!("09:45:00");
    });
    let by_leg = |room: i64| {
        drawn_with("positional", Some(2), |entry| {
            entry["source"] = json!({ "leg": "ce_short" });
            entry["buffer"]["value_paise"] = json!(room);
        })
    };
    assert!(same_range(&base, &buffered));
    assert!(!same_range(&base, &longer));
    assert!(!same_range(&base, &drawn_earlier("positional", Some(3))));
    assert!(!same_range(&drawn_earlier("intraday", None), &base));
    assert!(same_range(&by_leg(2_250), &by_leg(2_250)));
    assert!(!same_range(&by_leg(2_250), &by_leg(4_000)));
    let condition = condition(WINDOW, "spot > 0", 1, &[], |_| {});
    assert!(!same_range(&condition, &condition));
}

#[test]
fn trials_share_a_window_only_when_their_windows_are_the_same() {
    let bench = Bench::examples();
    let fields = fields(WEDNESDAY, WEDNESDAY);
    let intraday = [drawn_earlier("intraday", None)];
    let positional = [1, 3, 5].map(|days| drawn_earlier("positional", Some(days)));
    for documents in [
        [&positional[..], &intraday[..]].concat(),
        [&intraday[..], &positional[..]].concat(),
    ] {
        let catalogue = bench.catalogue(&fields);
        let scratch = tempfile::tempdir().unwrap();
        let input = bench.input(&documents[0], fields, &catalogue, scratch.path());
        let wave = Wave {
            documents: &documents,
            in_run: None,
            risk_free_rates: &[],
            market_rows: &[],
            minute_rows: &[],
            threads: 2,
            keep: Keep::RUN,
            entries_end: &[],
            ticks: None,
            prepared: None,
            daily: None,
        };
        let stop = AtomicBool::new(false);
        let waved = simulate_wave(&input, &wave, &mut |_| {}, &stop).unwrap();
        for (document, simulated) in documents.iter().zip(waved) {
            let alone = bench.simulate(document, fields, None);
            assert!(dates_of(&alone.events, "range_unknown").is_empty());
            assert_eq!(
                (simulated.fills, simulated.events),
                (alone.fills, alone.events)
            );
        }
    }
}
