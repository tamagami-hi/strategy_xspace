#[path = "ohlc_stock_rules.rs"]
mod rules;

use super::tests::stepped_outcome;
use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::candle_stock::stock_walker_on;
use crate::backtest::day::DayOutcome;
use crate::backtest::input::{FillModel, RunError, RunSummary};
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, equity, future, option, run_document_in, sids, stock_bench,
};
use crate::backtest::ohlc_support::{OhlcBench, SLIPPAGE, candles, ohlc_fields, on_a_stock};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use crate::tables::{InstrumentKind, LotSizeRow};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::macros::date;

const BAR: BarTimeframe = BarTimeframe::M1;
const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";

fn bench() -> OhlcBench {
    let mut bench = stock_bench();
    bench.lot_sizes.push(LotSizeRow {
        id: 905,
        underlying: "M&M".into(),
        instrument_kind: InstrumentKind::StockOption,
        lot_size: 200,
        first_expiry: date!(2026 - 10 - 01),
        verified: true,
    });
    bench
}

fn range(edit: impl FnOnce(&mut Value)) -> Value {
    let mut entry = json!({
        "type": "range_breakout", "kind": "intraday", "source": "spot",
        "range_start": "09:15:00", "range_end": "09:15:45",
        "breakout": "high", "buffer": { "type": "points", "value_paise": 10 },
        "on_high": { "open": [] }, "on_low": { "open": [] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    });
    edit(&mut entry);
    entry
}

fn breaking(symbol: &str, legs: Value, entry: Value) -> Value {
    let mut document = on_a_stock(symbol, legs);
    document["timing"]["entry"] = json!({ "between": ["09:16:00", "09:16:45"] });
    document["timing"]["exit_time"] = json!("09:17:30");
    document["timing"]["no_reentry_after"] = json!("09:17:30");
    document["entry"] = entry;
    document
}

fn ran_in(root: &Path, symbol: &str, document: Value) -> (TempDir, Result<RunSummary, RunError>) {
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    run_document_in(root, &bench(), (symbol, document), fields)
}

fn fills(folder: &TempDir) -> Vec<Fill> {
    read_table(&folder.path().join(FILLS_FILE)).unwrap()
}

fn told(events: &[Event], kind: &str) -> Vec<(i64, String)> {
    let named = events.iter().filter(|event| event.kind == kind);
    named
        .map(|event| (event.ts, event.detail.clone()))
        .collect()
}

fn events(folder: &TempDir) -> Vec<Event> {
    read_table(&folder.path().join(EVENTS_FILE)).unwrap()
}

#[test]
fn every_kind_of_leg_draws_the_same_range_from_its_stock_s_spot_and_breaks_it_at_the_same_moment() {
    let put = || option("pe", "PE", "sell");
    let mut seen = Vec::new();
    for legs in [
        json!([put()]),
        json!([future()]),
        json!([equity()]),
        json!([put(), future()]),
        json!([put(), equity()]),
    ] {
        let ids: Vec<Value> = legs
            .as_array()
            .unwrap()
            .iter()
            .map(|leg| leg["id"].clone())
            .collect();
        let entry = range(|entry| entry["on_high"] = json!({ "open": ids }));
        let (folder, result) = ran_in(&sids(), "M&M", breaking("M&M", legs, entry));
        result.unwrap();
        let opened = fills(&folder).into_iter().filter(|fill| fill.opens);
        assert!(opened.map(|fill| fill.ts).all(|ts| ts == ENTRY_MS));
        assert!(told(&events(&folder), "spot_unknown").is_empty());
        seen.push(told(&events(&folder), "breakout"));
    }
    let detail = json!({ "high_paise": 320_000, "low_paise": 319_900 }).to_string();
    assert_eq!(seen, vec![vec![(ENTRY_MS - 15_000, detail)]; 5]);
}

#[test]
fn an_options_strategy_opens_the_legs_of_the_end_that_broke_and_stops_at_the_other() {
    let legs = json!([option("ce", "CE", "sell"), option("pe", "PE", "sell")]);
    let sides = |entry: &mut Value| {
        entry["breakout"] = json!("either");
        entry["on_high"] = json!({ "open": ["pe"] });
        entry["on_low"] = json!({ "open": ["ce"] });
        entry["stop_loss_at_range"] = json!("opposite_end");
    };
    let high = breaking("INFY", legs.clone(), range(sides));
    let (folder, result) = ran_in(&sids(), "INFY", high);
    result.unwrap();
    let kept: Vec<(u16, i64, FillReason)> = fills(&folder)
        .iter()
        .map(|fill| (fill.leg, fill.ts, fill.reason))
        .collect();
    assert_eq!(kept[0], (1, ENTRY_MS, FillReason::Entry));
    assert_eq!(kept[1].2, FillReason::TimeExit);
    let low = range(|entry| {
        sides(entry);
        entry["range_start"] = json!("09:15:45");
        entry["range_end"] = json!("09:16:00");
    });
    let (folder, result) = ran_in(&sids(), "INFY", breaking("INFY", legs, low));
    result.unwrap();
    let kept: Vec<(u16, i64, FillReason)> = fills(&folder)
        .iter()
        .map(|fill| (fill.leg, fill.ts, fill.reason))
        .collect();
    assert_eq!(
        kept,
        [
            (0, ENTRY_MS, FillReason::Entry),
            (0, ENTRY_MS + 30_000, FillReason::StopLoss),
        ]
    );
}

#[test]
fn a_range_over_earlier_days_stays_refused_on_candles_for_every_kind_of_leg() {
    for legs in [json!([option("pe", "PE", "sell")]), json!([future()])] {
        for (kind, more) in [("btst", Value::Null), ("positional", json!(2))] {
            let entry = range(|entry| {
                let id = legs[0]["id"].clone();
                entry["kind"] = json!(kind);
                entry["on_high"] = json!({ "open": [id] });
                if !more.is_null() {
                    entry["range_days"] = more.clone();
                }
            });
            let document = breaking("M&M", legs.clone(), entry);
            let (_folder, result) = ran_in(&sids(), "M&M", document);
            let refused = result.unwrap_err().to_string();
            assert!(
                refused.starts_with("a breakout over earlier days' range on candles"),
                "{refused}"
            );
        }
    }
}

#[test]
fn a_futures_strategy_with_no_cash_candle_leaves_its_range_unknown_naming_the_file_once() {
    let held = copied(&sids());
    std::fs::remove_file(held.path().join(EQUITY)).unwrap();
    let entry = range(|entry| entry["on_high"] = json!({ "open": ["fut"] }));
    let document = breaking("M&M", json!([future()]), entry);
    let (folder, result) = ran_in(held.path(), "M&M", document);
    result.unwrap();
    assert!(fills(&folder).is_empty());
    let events = events(&folder);
    assert_eq!(told(&events, "range_unknown").len(), 1);
    let said = told(&events, "spot_unknown");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1.contains("no NSE:M&M-EQ candle"), "{}", said[0].1);
}

fn without_chain_spot(document: &Document, minutes: &[usize]) -> DayOutcome {
    let bench = bench();
    let root = sids();
    let on = candles(&root, PathOrder::Adverse);
    let ask = MinuteAsk {
        document,
        candles: on,
        bar: Some(BAR),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: DAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    };
    let whole = minute_day(&ask, None, &AtomicBool::new(false)).unwrap();
    let walked = (Some(BAR), bench.sessions.as_slice());
    let source = stock_walker_on((document, "INFY"), &on, walked).unwrap();
    let mut chain = source.read_chain(DAY).unwrap().unwrap();
    for minute in minutes {
        chain.reading.frames[*minute].spot = Default::default();
    }
    let held = MinuteDay {
        day: Arc::new(source.chain().unwrap().walk(&chain)),
        ..whole
    };
    stepped_outcome(&bench, document, &held, BAR)
}

#[test]
fn an_options_strategy_whose_chain_has_no_spot_in_the_window_says_so_once() {
    let entry = range(|entry| entry["on_high"] = json!({ "open": ["pe"] }));
    let json = breaking("INFY", json!([option("pe", "PE", "sell")]), entry);
    let outcome = without_chain_spot(&read_only(&json), &[0]);
    assert!(outcome.fills.is_empty(), "{:?}", outcome.fills);
    assert_eq!(told(&outcome.events, "range_unknown").len(), 1);
    let said = told(&outcome.events, "spot_unknown");
    let why = json!({ "why": "the option chain has no spot in the range's window, so the range is unknown" });
    assert_eq!(said, [(ENTRY_MS - 15_000, why.to_string())]);
}

#[test]
fn a_stock_s_option_names_its_chain_and_not_the_cash_price_when_its_level_has_no_reference() {
    let mut leg = option("pe", "PE", "sell");
    leg["strike"] = json!({ "type": "exact_strike", "strike_paise": 150_000 });
    leg["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 100 });
    let document = read_only(&on_a_stock("INFY", json!([leg])));
    let outcome = without_chain_spot(&document, &[1]);
    let reasons: Vec<FillReason> = outcome.fills.iter().map(|fill| fill.reason).collect();
    assert_eq!(reasons, [FillReason::Entry, FillReason::TimeExit]);
    let said = told(&outcome.events, "spot_unknown");
    assert_eq!(said.len(), 1, "{said:?}");
    let why = "the option chain has no spot at the leg's entry fill";
    assert!(said[0].1.contains(why), "{}", said[0].1);
}

#[test]
fn a_stock_s_option_whose_atm_strike_needs_a_spot_the_chain_lacks_names_the_cause() {
    let document = read_only(&on_a_stock("INFY", json!([option("pe", "PE", "sell")])));
    let outcome = without_chain_spot(&document, &[0, 1, 2]);
    assert!(outcome.fills.is_empty(), "{:?}", outcome.fills);
    assert_eq!(told(&outcome.events, "entry_missed").len(), 1);
    let said = told(&outcome.events, "spot_unknown");
    let why = "the option chain has no spot at the entry, so the leg's strike cannot be chosen";
    let detail = json!({ "why": why }).to_string();
    assert_eq!(said, [(ENTRY_MS - 15_000, detail)]);
    let late = without_chain_spot(&document, &[0]);
    assert_eq!(told(&late.events, "entry_delayed").len(), 1);
    assert!(told(&late.events, "spot_unknown").is_empty());
}
