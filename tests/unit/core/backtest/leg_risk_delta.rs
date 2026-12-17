use crate::archive::chain::columns::{PriceField, Side as ChainSide, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named};
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, edited, fields, sessions};
use crate::clock::unix_second;
use crate::greeks::frame_pricing;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use crate::view::View;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const STRIKE: i64 = 2_505_000;
const REACH: f64 = 0.6;
const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 52_500_000,
};

type Row = (i64, Side, i64, FillReason);

fn second(at: Time) -> u64 {
    unix_second(DAY_1, at)
}

fn bought_put(target: Value) -> Document {
    edited(|doc| {
        let mut leg = doc["legs"][1].clone();
        leg["action"] = json!("buy");
        leg["strike"] = json!({ "type": "exact_strike", "strike_paise": STRIKE });
        leg["risk"]["stop_loss"] = Value::Null;
        leg["risk"]["target"] = target;
        leg["reentry"] = Value::Null;
        doc["legs"] = json!([leg]);
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
    })
}

fn fills_of(folder: &Path) -> Vec<Row> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.side, f.fill_price, f.reason))
        .collect()
}

fn kinds_of(folder: &Path) -> Vec<String> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events.into_iter().map(|event| event.kind).collect()
}

fn day_view() -> View {
    let root = fixtures().join("examples");
    let day = DayColumns::open(&root, named("NIFTY"), DAY_1, &WIRE_ORDER).unwrap();
    View::new(Arc::new(day))
}

fn first_reaching(from: u64) -> u64 {
    let mut view = day_view();
    let rows = sessions();
    (from..second(time!(15:15)))
        .find(|at| {
            view.advance(*at);
            let Some(snapshot) = view.at(*at) else {
                return false;
            };
            let position = snapshot.position_of(STRIKE).unwrap();
            let pricing = frame_pricing(&snapshot, &[RATE], &rows).unwrap();
            let delta = pricing.greeks(&snapshot, ChainSide::Put, position).unwrap();
            delta.delta.abs() >= REACH
        })
        .unwrap()
}

fn bid_at(at: u64) -> i64 {
    let mut view = day_view();
    view.advance(at);
    let snapshot = view.at(at).unwrap();
    let position = snapshot.position_of(STRIKE).unwrap();
    snapshot
        .price(ChainSide::Put, PriceField::Bid, position)
        .unwrap()
}

fn ms(at: u64) -> i64 {
    at as i64 * 1000
}

#[test]
fn a_bought_put_takes_its_target_when_its_absolute_delta_reaches_the_level() {
    let bench = Bench::examples();
    let document = bought_put(json!({ "type": "delta", "value": REACH }));
    let rates = [RATE];
    let extras = Extras {
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let (folder, _) = bench.run_with(&document, fields(DAY_1, DAY_1), &extras);
    let filled = second(time!(09:20:01));
    let decided = first_reaching(filled);
    assert_eq!(decided, second(time!(09:24:12)));
    let rows = fills_of(folder.path());
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(
        (rows[0].0, rows[0].1, rows[0].3),
        (ms(filled), Side::Buy, FillReason::Entry)
    );
    assert_eq!(
        rows[1],
        (
            ms(decided + 1),
            Side::Sell,
            bid_at(decided + 1),
            FillReason::Target
        )
    );
}

#[test]
fn an_unknown_delta_never_fires_and_the_day_names_the_missing_rate() {
    let bench = Bench::examples();
    let document = bought_put(json!({ "type": "delta", "value": REACH }));
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    let reasons: Vec<FillReason> = fills_of(folder.path()).iter().map(|row| row.3).collect();
    assert_eq!(reasons, [FillReason::Entry, FillReason::TimeExit]);
    assert!(kinds_of(folder.path()).contains(&"no_risk_free_rate".to_string()));
}
