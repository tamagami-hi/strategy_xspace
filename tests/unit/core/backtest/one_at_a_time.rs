use super::determinism::files_under;
use super::leg_risk::{DAY_1, Row, bare, fills_of, ms, pct};
use crate::backtest::support::{Bench, edited, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::macros::time;

const ATM: i64 = 2_500_000;

fn one_at_a_time(edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["strike"] = json!({ "type": "exact_strike", "strike_paise": ATM });
        }
        doc["one_at_a_time"] = json!({ "pick": "highest_premium", "max_entries": 10 });
        edit(doc);
    })
}

fn run(document: &Document) -> (Vec<Row>, Vec<Event>) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(document, fields(DAY_1, DAY_1));
    summary.unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills_of(folder.path()), events)
}

fn opened(rows: &[Row]) -> Vec<Row> {
    rows.iter()
        .copied()
        .filter(|row| row.5 == FillReason::Entry || row.5 == FillReason::ReEntry)
        .collect()
}

fn picks(events: &[Event]) -> Vec<(i64, Value)> {
    events
        .iter()
        .filter(|event| event.kind == "one_at_a_time_pick")
        .map(|event| (event.ts, serde_json::from_str(&event.detail).unwrap()))
        .collect()
}

fn most_held(rows: &[Row]) -> i64 {
    let mut ordered = rows.to_vec();
    ordered.sort_by_key(|row| {
        (
            row.0,
            row.5 == FillReason::Entry || row.5 == FillReason::ReEntry,
        )
    });
    ordered
        .iter()
        .scan(0i64, |held, row| {
            let opens = row.5 == FillReason::Entry || row.5 == FillReason::ReEntry;
            *held += if opens { 1 } else { -1 };
            Some(*held)
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn with_both_legs_qualifying_at_9_20_only_the_richer_one_opens() {
    let (rows, events) = run(&one_at_a_time(|_| {}));
    assert_eq!(
        opened(&rows),
        [(
            ms(time!(09:20:01)),
            ms(time!(09:20)),
            0,
            Side::Sell,
            10_140,
            FillReason::Entry
        )]
    );
    let candidates = json!([
        { "leg": "ce_short", "strike_paise": ATM, "price_paise": 10_170 },
        { "leg": "pe_short", "strike_paise": ATM, "price_paise": 9_710 },
    ]);
    assert_eq!(
        picks(&events),
        [(
            ms(time!(09:20)),
            json!({ "leg": "ce_short", "candidates": candidates })
        )]
    );
}

#[test]
fn a_leg_held_keeps_every_other_leg_shut_however_rich_it_grows() {
    let (rows, events) = run(&one_at_a_time(|_| {}));
    assert!(rows.iter().all(|row| row.2 == 0), "{rows:?}");
    assert_eq!(most_held(&rows), 1);
    assert!(events.iter().all(|event| event.kind != "order_refused"));
}

#[test]
fn after_its_target_the_richer_leg_at_that_later_decision_opens_and_it_can_be_the_other_side() {
    let document = one_at_a_time(|doc| doc["legs"][0]["risk"]["target"] = pct(9));
    let (rows, events) = run(&document);
    assert_eq!(
        opened(&rows),
        [
            (
                ms(time!(09:20:01)),
                ms(time!(09:20)),
                0,
                Side::Sell,
                10_140,
                FillReason::Entry
            ),
            (
                ms(time!(09:24:14)),
                ms(time!(09:24:13)),
                1,
                Side::Sell,
                10_600,
                FillReason::ReEntry
            ),
        ]
    );
    assert_eq!(most_held(&rows), 1);
    let chosen: Vec<(i64, Value)> = picks(&events)
        .into_iter()
        .map(|(ts, detail)| (ts, detail["leg"].clone()))
        .collect();
    assert_eq!(
        chosen,
        [
            (ms(time!(09:20)), json!("ce_short")),
            (ms(time!(09:24:13)), json!("pe_short"))
        ]
    );
}

#[test]
fn with_no_leg_qualifying_it_opens_at_the_first_later_decision_where_one_does() {
    let document = one_at_a_time(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["strike"]["min_premium_paise"] = json!(10_500);
        }
    });
    let (rows, events) = run(&document);
    assert_eq!(
        opened(&rows),
        [(
            ms(time!(09:24:13)),
            ms(time!(09:24:12)),
            1,
            Side::Sell,
            10_590,
            FillReason::Entry
        )]
    );
    let candidates = json!([
        { "leg": "ce_short", "reason": "under_min_premium" },
        { "leg": "pe_short", "strike_paise": ATM, "price_paise": 10_580 },
    ]);
    assert_eq!(
        picks(&events),
        [(
            ms(time!(09:24:12)),
            json!({ "leg": "pe_short", "candidates": candidates })
        )]
    );
    assert!(events.iter().all(|event| event.kind != "under_min_premium"));
}

#[test]
fn a_null_one_at_a_time_runs_byte_for_byte_as_a_strategy_written_before_it() {
    let bench = Bench::examples();
    let written = |document: &Document| {
        let (folder, summary) = bench.run(document, fields(DAY_1, DAY_1));
        summary.unwrap();
        let mut found = BTreeMap::new();
        files_under(folder.path(), folder.path(), &mut found);
        found
    };
    let before = written(&edited(|_| {}));
    let with_null = written(&edited(|doc| doc["one_at_a_time"] = Value::Null));
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        with_null.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &before {
        assert!(with_null[name] == *bytes, "{name:?} differs");
    }
}
