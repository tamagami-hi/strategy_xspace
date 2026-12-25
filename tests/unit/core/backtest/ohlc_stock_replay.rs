use super::tests::{Ran, stepped};
use crate::backtest::candle_replay::{MinuteAsk, minute_day};
use crate::backtest::input::FillModel;
use crate::backtest::ohlc_stock_support::{DAY, equity, future, option, run, sids, stock_bench};
use crate::backtest::ohlc_support::{OhlcBench, candles, ohlc_fields, on_a_stock};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::series::BarTimeframe;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;

fn ran(bench: &OhlcBench, symbol: &str, legs: Value) -> (Ran, Vec<String>) {
    let (folder, result) = run(bench, symbol, legs, ohlc_fields(DAY, DAY));
    let summary = result.unwrap();
    let read = |file: &str| folder.path().join(file);
    let fills: Vec<Fill> = read_table(&read(FILLS_FILE)).unwrap();
    let events: Vec<Event> = read_table(&read(EVENTS_FILE)).unwrap();
    let days: Vec<DailyRow> = read_table(&read(DAILY_FILE)).unwrap();
    ((fills, events, days), summary.metrics.labels)
}

fn the_same(symbol: &str, legs: Value) -> Ran {
    let bench = stock_bench();
    let document = read_only(&on_a_stock(symbol, legs.clone()));
    let (ran, labels) = ran(&bench, symbol, legs);
    let root = sids();
    let ask = MinuteAsk {
        document: &document,
        candles: candles(&root, PathOrder::Adverse),
        bar: Some(BarTimeframe::M1),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: DAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    };
    let minute = minute_day(&ask, None, &AtomicBool::new(false)).unwrap();
    assert!(minute.minute_rows.is_empty());
    let held: BTreeSet<&String> = labels.iter().collect();
    assert!(
        minute.labels.iter().all(|label| held.contains(label)),
        "{:?} not all in {labels:?}",
        minute.labels
    );
    assert!(minute.labels[0].starts_with("OHLC 1m (FYERS)"));
    assert_eq!(stepped(&bench, &document, &minute, BarTimeframe::M1), ran);
    ran
}

#[test]
fn a_stock_s_future_and_equity_candle_day_stepped_gives_its_minutes_run() {
    let (fills, _, days) = the_same("M&M", serde_json::json!([future(), equity()]));
    assert_eq!(fills.len(), 4, "{fills:?}");
    assert!(days[0].net_pnl.is_some(), "{days:?}");
}

#[test]
fn a_stock_s_options_candle_day_stepped_gives_its_minutes_run() {
    let legs = serde_json::json!([option("pe", "PE", "sell"), option("ce", "CE", "buy")]);
    let (fills, _, _) = the_same("INFY", legs);
    assert_eq!(fills.len(), 4, "{fills:?}");
}
