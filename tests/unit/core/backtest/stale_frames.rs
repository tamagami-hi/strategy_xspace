use super::support::{Bench, FIRST};
use crate::archive::support::{fixtures, ltp_frame, write_day_file};
use crate::backtest::input::{Extras, RunFields, RunInput};
use crate::backtest::record::{HeldDay, RUN_FILE, RunRecord};
use crate::backtest::run::run_with;
use crate::backtest::support::{fields, read_only, strategy};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::support::example_a;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Time;
use time::macros::time;

const SPOT: i64 = 2_420_000;

fn second(at: Time) -> u64 {
    unix_second(FIRST, at)
}

fn gapped_archive(chain_at: &[Time]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let matrix = root.path().join("INDICES_FnO");
    std::fs::create_dir_all(&matrix).unwrap();
    let source = fixtures().join("examples/matrix-runs/regular/INDICES_FnO/2026-10-29.bin.zst");
    std::fs::copy(source, matrix.join("2026-10-29.bin.zst")).unwrap();
    let frames: Vec<Vec<u8>> = chain_at
        .iter()
        .map(|at| ltp_frame(second(*at) * 1_000 + 700, SPOT, &[(SPOT, 10_000, 10_000)]))
        .collect();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-29", "2026-11-03", &records);
    root
}

fn reading_spot() -> Document {
    let mut json = example_a();
    json["legs"].as_array_mut().unwrap().truncate(1);
    let leg = &mut json["legs"][0];
    leg["instrument"] = json!({ "type": "future", "slot": "current" });
    leg["strike"] = Value::Null;
    leg["risk"]["stop_loss"] = Value::Null;
    leg["reentry"] = Value::Null;
    json["parameters"] = json!({});
    json["overall_risk"] = Value::Null;
    json["filters"]["dte"] = Value::Null;
    json["timing"] = json!({
        "entry": { "at": "09:15:06" },
        "exit_time": "09:15:20",
        "no_reentry_after": "09:15:20"
    });
    json["exit_conditions"] = json!([{ "expr": "spot > 99999999", "exit": "all" }]);
    read_only(&json)
}

struct Ran {
    entries: Vec<i64>,
    events: Vec<(i64, String, Value)>,
    record: RunRecord,
}

fn ran(chain_at: &[Time]) -> Ran {
    let archive = gapped_archive(chain_at);
    let mut bench = Bench::new("regular");
    bench.archive = archive.path().to_path_buf();
    for session in &mut bench.sessions {
        session.close = time!(09:15:30);
    }
    let document = reading_spot();
    let fields = RunFields {
        fill_delay_seconds: Some(0),
        ..fields(FIRST, FIRST)
    };
    let catalogue = bench.catalogue(&document, fields);
    let folder = tempfile::tempdir().unwrap();
    let input = RunInput {
        document: &document,
        strategy: strategy(),
        fields,
        brokerage: None,
        archive: &bench.archive,
        registry: &bench.registry,
        tables: bench.tables(),
        catalogue: &catalogue,
        folder: folder.path(),
        store: None,
    };
    let run = run_with(
        &input,
        &Extras::default(),
        &mut |_| {},
        &AtomicBool::new(false),
    );
    run.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    Ran {
        entries: events
            .iter()
            .filter(|event| event.kind == "order" && event.detail.contains("\"entry\""))
            .map(|event| event.ts)
            .collect(),
        events: events
            .into_iter()
            .filter(|event| event.kind.starts_with("decisions_"))
            .map(|event| {
                (
                    event.ts,
                    event.kind,
                    serde_json::from_str(&event.detail).unwrap(),
                )
            })
            .collect(),
        record: read_json(&folder.path().join(RUN_FILE)).unwrap(),
    }
}

fn ms(at: Time) -> i64 {
    second(at) as i64 * 1_000
}

#[test]
fn a_decision_reading_a_frame_over_five_seconds_old_waits_for_a_fresh_one() {
    let found = ran(&[time!(09:15:00), time!(09:15:07)]);
    assert_eq!(found.entries, [ms(time!(09:15:08))]);
    assert_eq!(
        found.events,
        [
            (
                ms(time!(09:15:06)),
                "decisions_held".to_string(),
                json!({ "sources": [{ "source": "chain", "age_seconds": 6 }] })
            ),
            (
                ms(time!(09:15:08)),
                "decisions_resumed".to_string(),
                json!({ "held": 1, "seconds": 2 })
            ),
        ]
    );
    let held = HeldDay {
        date: FIRST,
        held: 1,
    };
    assert_eq!(found.record.held_decisions, Some(vec![held]));
}

#[test]
fn a_frame_five_seconds_old_still_decides() {
    let found = ran(&[time!(09:15:01)]);
    assert_eq!(found.entries, [ms(time!(09:15:06))]);
    let first = found
        .events
        .first()
        .map(|(ts, kind, _)| (*ts, kind.as_str()));
    assert_eq!(first, Some((ms(time!(09:15:08)), "decisions_held")));
}

#[test]
fn a_day_with_no_gap_holds_nothing() {
    let found = ran(&[0, 2, 4, 6, 8].map(|at| Time::from_hms(9, 15, at).unwrap()));
    assert_eq!(found.entries, [ms(time!(09:15:06))]);
    assert!(found.events.is_empty(), "{:?}", found.events);
    assert_eq!(found.record.held_decisions, Some(vec![]));
}

#[test]
fn a_gap_that_lasts_to_the_close_is_counted_at_the_close() {
    let found = ran(&[time!(09:15:00)]);
    assert!(found.entries.is_empty());
    let kinds: Vec<&str> = found
        .events
        .iter()
        .map(|(_, kind, _)| kind.as_str())
        .collect();
    assert_eq!(kinds, ["decisions_held", "decisions_held_to_close"]);
    assert_eq!(found.events[1].2, json!({ "held": 2, "seconds": 24 }));
}
