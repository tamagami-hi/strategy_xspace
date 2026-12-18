use super::determinism::files_under;
use super::leg_risk::{DAY_1, Row, bare, fills_of, ms, pct};
use crate::archive::chain::columns::{PriceField, Side as ChainSide, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named};
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, edited, fields, sessions};
use crate::clock::unix_second;
use crate::greeks::frame_pricing;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use crate::view::View;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::macros::{date, time};

const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 52_500_000,
};
const DELTA: f64 = 0.25;
const FLOOR: i64 = 4_000;

fn events_of(folder: &Path, kind: &str) -> Vec<(i64, Option<u16>, Value)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .iter()
        .filter(|event| event.kind == kind)
        .map(|event| {
            let detail = serde_json::from_str(&event.detail).unwrap();
            (event.ts, event.leg, detail)
        })
        .collect()
}

fn of_leg(rows: &[Row], leg: u16) -> Vec<Row> {
    rows.iter().copied().filter(|row| row.2 == leg).collect()
}

fn floor_detail(strike: i64, price: i64, floor: i64) -> Value {
    json!({ "strike_paise": strike, "price_paise": price, "min_premium_paise": floor })
}

fn day_view() -> View {
    let day = DayColumns::open(
        &fixtures().join("examples"),
        named("NIFTY"),
        DAY_1,
        &WIRE_ORDER,
    );
    View::new(Arc::new(day.unwrap()))
}

fn delta_put_frames() -> Vec<(u64, usize, i64, i64)> {
    let mut view = day_view();
    let rows = sessions();
    let from = unix_second(DAY_1, time!(09:20:00));
    let to = unix_second(DAY_1, time!(15:15:00));
    (from..to)
        .filter_map(|at| {
            view.advance(at);
            let snapshot = view.at(at)?;
            let pricing = frame_pricing(&snapshot, &[RATE], &rows).ok()?;
            let nearest = (0..snapshot.strikes().len())
                .filter_map(|position| {
                    let greeks = pricing.greeks(&snapshot, ChainSide::Put, position).ok()?;
                    Some((position, (greeks.delta.abs() - DELTA).abs()))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))?
                .0;
            let ltp = snapshot.price(ChainSide::Put, PriceField::Ltp, nearest)?;
            Some((at, nearest, snapshot.strikes()[nearest], ltp))
        })
        .collect()
}

fn next_put_bid(after: u64, position: usize) -> (u64, i64) {
    let mut view = day_view();
    (after + 1..)
        .find_map(|at| {
            view.advance(at);
            let bid = view
                .at(at)?
                .price(ChainSide::Put, PriceField::Bid, position)?;
            Some((at, bid))
        })
        .unwrap()
}

fn delta_straddle(floor: Value) -> Document {
    bare(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["strike"] =
                json!({ "type": "closest_delta", "target": DELTA, "min_premium_paise": floor });
        }
    })
}

#[test]
fn a_delta_leg_under_its_floor_at_entry_opens_at_the_first_later_second_its_strike_meets_it() {
    let frames = delta_put_frames();
    let (at, _, strike, ltp) = frames[0];
    assert_eq!(
        (at, strike, ltp),
        (unix_second(DAY_1, time!(09:20:00)), 2_480_000, 3_710)
    );
    let (decided, position, _, _) = *frames.iter().find(|(_, _, _, ltp)| *ltp >= FLOOR).unwrap();
    let (filled, bid) = next_put_bid(decided, position);
    let rates = [RATE];
    let extras = Extras {
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let bench = Bench::examples();
    let (folder, _) = bench.run_with(&delta_straddle(json!(FLOOR)), fields(DAY_1, DAY_1), &extras);
    let rows = fills_of(folder.path());
    let call = of_leg(&rows, 0);
    assert_eq!(
        call.first(),
        Some(&(
            ms(time!(09:20:01)),
            ms(time!(09:20)),
            0,
            Side::Sell,
            4_140,
            FillReason::Entry
        ))
    );
    let put = of_leg(&rows, 1);
    assert_eq!(
        put.first(),
        Some(&(
            filled as i64 * 1000,
            decided as i64 * 1000,
            1,
            Side::Sell,
            bid,
            FillReason::Entry
        ))
    );
    assert_eq!(
        put.iter().filter(|row| row.5 == FillReason::Entry).count(),
        1
    );
    assert_eq!(
        events_of(folder.path(), "under_min_premium"),
        [(
            ms(time!(09:20)),
            Some(1),
            floor_detail(2_480_000, 3_710, FLOOR)
        )]
    );
    assert!(events_of(folder.path(), "unresolved_leg").is_empty());
    assert!(events_of(folder.path(), "skip_day").is_empty());
}

fn target_reentry(floor: Value) -> Document {
    bare(|doc| {
        doc["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000, "min_premium_paise": floor });
        doc["legs"][0]["risk"]["target"] = pct(9);
        doc["legs"][0]["reentry"] = json!({ "on": "target", "type": "re_asap", "max_count": 1 });
    })
}

#[test]
fn a_re_entry_under_its_floor_stays_armed_opens_when_its_strike_meets_it_and_counts_once() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&target_reentry(json!(9_300)), fields(DAY_1, DAY_1));
    assert_eq!(
        of_leg(&fills_of(folder.path()), 0),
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
                ms(time!(09:24:13)),
                ms(time!(09:24:12)),
                0,
                Side::Buy,
                9_160,
                FillReason::Target
            ),
            (
                ms(time!(09:45:01)),
                ms(time!(09:45)),
                0,
                Side::Sell,
                9_510,
                FillReason::ReEntry
            ),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Buy,
                9_020,
                FillReason::TimeExit
            ),
        ]
    );
    assert_eq!(
        events_of(folder.path(), "under_min_premium"),
        [(
            ms(time!(09:24:13)),
            Some(0),
            floor_detail(2_500_000, 9_150, 9_300)
        )]
    );
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let counts: Vec<i16> = trades
        .iter()
        .filter(|trade| trade.leg == 0)
        .map(|trade| trade.re_entry_count)
        .collect();
    assert_eq!(counts, [0, 1]);
}

fn waiting_call(no_reentry_after: Value, exit_time: &str) -> Document {
    bare(|doc| {
        doc["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_490_000, "min_premium_paise": 13_500 });
        doc["timing"]["no_reentry_after"] = no_reentry_after;
        doc["timing"]["exit_time"] = json!(exit_time);
    })
}

#[test]
fn a_floor_wait_ends_at_no_reentry_after_or_else_at_the_exit() {
    let bench = Bench::examples();
    let call = |document: &Document| {
        let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
        of_leg(&fills_of(folder.path()), 0)
    };
    assert_eq!(call(&waiting_call(json!("11:00:00"), "15:15:00")), []);
    assert_eq!(call(&waiting_call(Value::Null, "11:00:00")), []);
    assert_eq!(
        call(&waiting_call(json!("12:00:00"), "15:15:00")).first(),
        Some(&(
            ms(time!(11:42:17)),
            ms(time!(11:42:16)),
            0,
            Side::Sell,
            15_660,
            FillReason::Entry
        ))
    );
}

#[test]
fn a_floor_wait_that_ends_without_opening_says_so_once_and_one_that_opens_does_not() {
    let bench = Bench::examples();
    let ended = |document: &Document| {
        let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
        events_of(folder.path(), "floor_wait_ended")
    };
    let at = ms(time!(11:42:16));
    assert_eq!(
        ended(&waiting_call(json!("11:00:00"), "15:15:00")),
        [(at, Some(0), json!({ "reason": "no_reentry_after" }))]
    );
    assert_eq!(
        ended(&waiting_call(Value::Null, "11:00:00")),
        [(at, Some(0), json!({ "reason": "exit" }))]
    );
    assert_eq!(ended(&waiting_call(json!("12:00:00"), "15:15:00")), []);
}

#[test]
fn a_null_floor_runs_byte_for_byte_as_a_strategy_written_before_it() {
    let bench = Bench::examples();
    let written = |document: &Document| {
        let (folder, summary) = bench.run(document, fields(DAY_1, DAY_1));
        summary.unwrap();
        let mut found = BTreeMap::new();
        files_under(folder.path(), folder.path(), &mut found);
        found
    };
    let before = written(&edited(|_| {}));
    let with_null = written(&edited(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["strike"]["min_premium_paise"] = Value::Null;
        }
    }));
    assert!(!before.is_empty());
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        with_null.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &before {
        assert!(with_null[name] == *bytes, "{name:?} differs");
    }
}
