use crate::archive::support::{Cell, cell_frame, fixtures, write_day_file};
use crate::backtest::input::Extras;
use crate::backtest::matrix::day_sources;
use crate::backtest::support::{Bench, fields, future_reading, read_only};
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::market_table::rows::MarketRow;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::path::Path;
use time::Date;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 29);
const SPOT: i64 = 2_401_000;
const CHAIN: &str = "INDICES/NIFTY/2026-10-29.bin.zst";
const RISES_AT: u64 = 2;

fn chain_of(archive: &Path) {
    let frames: Vec<Vec<u8>> = (0..9)
        .map(|second| {
            let puts = if second < RISES_AT { 1 } else { 3 };
            let rows: Vec<(i64, Cell, Cell)> = (0..9)
                .map(|step| {
                    let strike = 2_380_000 + step * 5_000;
                    let cell = |own: i64, oi: i64| {
                        let ltp = 10_000 + own.max(0) + second as i64 * 20;
                        Cell {
                            ltp,
                            oi,
                            volume: 900,
                            bid: ltp - 10,
                            ask: ltp + 10,
                        }
                    };
                    let away = SPOT - strike;
                    (strike, cell(away, 100), cell(-away, 100 * puts))
                })
                .collect();
            let at = unix_second(DAY, time!(09:15)) + second;
            cell_frame(at * 1_000, SPOT, &rows)
        })
        .collect();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(archive, "NIFTY", "2026-10-29", "2026-11-03", &records);
}

fn bench() -> Bench {
    let archive = copied(&fixtures().join("examples/matrix-runs/regular"));
    chain_of(archive.path());
    Bench::written(archive).with_nifty_futures()
}

fn trading_the_option(expr: &str) -> Document {
    let mut json = serde_json::to_value(future_reading(expr)).unwrap();
    json["legs"][0]["instrument"] = json!({ "type": "option", "side": "CE" });
    json["legs"][0]["strike"] = json!({ "type": "strike_type", "selection": "ATM" });
    read_only(&json)
}

fn entered(bench: &Bench, document: &Document, closes: &[MarketRow]) -> (Vec<i64>, Vec<Event>) {
    let rates = [RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 65_000_000,
    }];
    let extras = Extras {
        market_rows: closes,
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let (folder, result) = bench.run_with(document, fields(DAY, DAY), &extras);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let opens = fills.iter().filter(|fill| fill.opens);
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (opens.map(|fill| fill.decision_ts).collect(), events)
}

fn closed(on: Date, iv: f64) -> MarketRow {
    MarketRow {
        date: on,
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: None,
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: Some(iv),
    }
}

fn after(second: u64) -> Vec<i64> {
    vec![(unix_second(DAY, time!(09:15)) + second) as i64 * 1_000]
}

#[test]
fn a_future_reads_the_put_call_ratio_when_an_option_strategy_does() {
    let bench = bench();
    for (expr, second) in [
        ("pcr(\"oi\", \"all\", 1) > 2", RISES_AT),
        ("pcr(\"oi\", \"atm_n\", 2) > 2", RISES_AT),
        ("pcr(\"volume\", \"all\", 1) > 0", 0),
    ] {
        let (future, events) = entered(&bench, &future_reading(expr), &[]);
        assert_eq!(future, after(second), "{expr}");
        assert!(events.iter().all(|event| event.kind != "chain_unread"));
        let (option, _) = entered(&bench, &trading_the_option(expr), &[]);
        assert_eq!(future, option, "{expr}");
    }
}

#[test]
fn a_future_reads_the_iv_rank_over_the_earlier_days_an_option_strategy_reads() {
    let bench = bench();
    let expr = "iv_rank(2) >= 0 or iv_rank(2) < 0";
    let earlier = [
        closed(date!(2026 - 10 - 27), 0.1),
        closed(date!(2026 - 10 - 28), 0.2),
    ];
    for (closes, at) in [(&earlier[..], after(0)), (&earlier[1..], Vec::new())] {
        let (future, _) = entered(&bench, &future_reading(expr), closes);
        assert_eq!(future, at);
        let (option, _) = entered(&bench, &trading_the_option(expr), closes);
        assert_eq!(future, option);
    }
}

fn with_no_filter(expr: &str) -> Document {
    let mut json = serde_json::to_value(future_reading(expr)).unwrap();
    json["filters"]["vix"] = Value::Null;
    read_only(&json)
}

#[test]
fn only_a_future_that_reads_the_chain_opens_it_and_a_day_without_one_is_named() {
    let bench = bench();
    let ratio = with_no_filter("pcr(\"oi\", \"all\", 1) > 2");
    let own = with_no_filter("future(\"current\") > 0");
    let opens = |document: &Document| {
        let sources = day_sources(&bench.archive, std::slice::from_ref(document)).unwrap();
        sources.chain.is_some()
    };
    assert_eq!((opens(&own), opens(&ratio)), (false, true));
    std::fs::remove_file(bench.archive.join(CHAIN)).unwrap();
    let (fills, events) = entered(&bench, &ratio, &[]);
    assert!(fills.is_empty());
    let named = events.iter().filter(|event| event.kind == "chain_unread");
    let named: Vec<&str> = named.map(|event| event.detail.as_str()).collect();
    assert_eq!(named.len(), 1, "{events:?}");
    let why = "INDICES/NIFTY has no file for the day";
    assert!(named[0].contains(why), "{}", named[0]);
}
