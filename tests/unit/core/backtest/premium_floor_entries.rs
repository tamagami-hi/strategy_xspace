use super::leg_risk::{DAY_1, Row, bare, fills_of, ms};
use crate::backtest::support::{Bench, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::time;

fn run(document: &Document) -> (Vec<Row>, Vec<Event>) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(document, fields(DAY_1, DAY_1));
    summary.unwrap();
    let events = read_table(&Path::new(folder.path()).join(EVENTS_FILE)).unwrap();
    (fills_of(folder.path()), events)
}

fn kinds(events: &[Event]) -> Vec<&str> {
    events.iter().map(|event| event.kind.as_str()).collect()
}

fn opened(rows: &[Row]) -> Vec<Row> {
    rows.iter()
        .copied()
        .filter(|row| row.5 == FillReason::Entry)
        .collect()
}

fn floored(strike_paise: i64, floor: i64) -> Value {
    json!({ "type": "exact_strike", "strike_paise": strike_paise, "min_premium_paise": floor })
}

#[test]
fn a_condition_whose_every_leg_is_under_its_floor_keeps_the_day_and_each_leg_opens_later() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": "time >= 09:45:00", "max_entries": 1 });
        doc["legs"][0]["strike"] = floored(2_500_000, 10_000);
        doc["legs"][1]["strike"] = floored(2_480_000, 6_000);
    });
    let (rows, events) = run(&document);
    assert_eq!(
        opened(&rows),
        [
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                0,
                Side::Sell,
                12_660,
                FillReason::Entry
            ),
            (
                ms(time!(14:00:00)),
                ms(time!(13:59:59)),
                1,
                Side::Sell,
                6_095,
                FillReason::Entry
            ),
        ]
    );
    let waits: Vec<(i64, Option<u16>)> = events
        .iter()
        .filter(|event| event.kind == "under_min_premium")
        .map(|event| (event.ts, event.leg))
        .collect();
    assert_eq!(
        waits,
        [(ms(time!(09:45)), Some(0)), (ms(time!(09:45)), Some(1))]
    );
    assert!(!kinds(&events).contains(&"skip_day"));
}

#[test]
fn a_breakout_follows_its_leg_source_whatever_that_leg_s_floor() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({
            "type": "range_breakout", "kind": "intraday", "source": { "leg": "ce_short" },
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 0 },
            "on_high": { "open": ["pe_short"] }, "on_low": { "open": ["ce_short"] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
        doc["legs"][0]["strike"]["min_premium_paise"] = json!(99_999);
    });
    let (rows, events) = run(&document);
    assert!(!kinds(&events).contains(&"source_unresolved"));
    assert_eq!(
        opened(&rows),
        [(
            ms(time!(11:42:17)),
            ms(time!(11:42:16)),
            1,
            Side::Sell,
            9_080,
            FillReason::Entry
        )]
    );
}

#[test]
fn under_overall_momentum_a_leg_under_its_floor_waits_for_the_others_to_enter() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        doc["entry"] = json!({
            "type": "overall_momentum", "on": "combined_premium",
            "move": "points_up", "value_paise": 300
        });
        doc["legs"][0]["strike"]["min_premium_paise"] = json!(10_200);
    });
    let (rows, events) = run(&document);
    assert_eq!(
        opened(&rows),
        [
            (
                ms(time!(09:24:13)),
                ms(time!(09:24:12)),
                1,
                Side::Sell,
                10_590,
                FillReason::Entry
            ),
            (
                ms(time!(09:24:14)),
                ms(time!(09:24:13)),
                0,
                Side::Sell,
                10_630,
                FillReason::Entry
            ),
        ]
    );
    let waits: Vec<(i64, Option<u16>, String)> = events
        .iter()
        .filter(|event| event.kind == "under_min_premium")
        .map(|event| (event.ts, event.leg, event.detail.clone()))
        .collect();
    let detail = r#"{"min_premium_paise":10200,"price_paise":10170,"strike_paise":2500000}"#;
    assert_eq!(waits, [(ms(time!(09:20)), Some(0), detail.to_string())]);
}
