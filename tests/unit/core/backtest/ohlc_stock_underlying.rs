use crate::archive::source::opens::take;
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, equity, future, option, run_document_in, sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, ohlc_fields, on_a_stock, without_candles};
use crate::candles::names::Place;
use crate::candles::read::read_chain;
use crate::candles::support::copied;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

type Exit = (i64, i64, FillReason);

const LOW_MS: i64 = ENTRY_MS + 15_000;
const HIGH_MS: i64 = ENTRY_MS + 30_000;
const CLOSE_MS: i64 = ENTRY_MS + 45_000;
const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
const CHAIN: &str = "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst";

fn underlying(paise: i64) -> Value {
    json!({ "type": "underlying", "value_paise": paise })
}

fn risked(leg: Value, edit: impl FnOnce(&mut Value)) -> Value {
    let mut leg = leg;
    edit(&mut leg["risk"]);
    leg
}

fn ran_in(root: &Path, leg: Value) -> TempDir {
    let mut document = on_a_stock("M&M", json!([leg]));
    document["timing"]["exit_time"] = json!("09:17:30");
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(root, &stock_bench(), ("M&M", document), fields);
    result.unwrap();
    folder
}

fn exit_of(folder: &TempDir) -> Exit {
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let exits: Vec<Exit> = fills
        .iter()
        .filter(|fill| !fill.opens)
        .map(|fill| (fill.ts, fill.fill_price, fill.reason))
        .collect();
    assert_eq!(exits.len(), 1, "{exits:?}");
    exits[0]
}

fn unknowns(folder: &TempDir) -> Vec<Event> {
    let mut events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    events.retain(|event| event.kind == "spot_unknown");
    events
}

#[test]
fn a_stop_on_the_underlying_exits_a_stock_s_future_and_equity_where_its_cash_price_fell_that_far() {
    for (leg, low) in [(future(), 321_000), (equity(), 320_000)] {
        let stopped = risked(leg, |risk| risk["stop_loss"] = underlying(100));
        let folder = ran_in(&sids(), stopped);
        assert_eq!(exit_of(&folder), (LOW_MS, low - 50, FillReason::StopLoss));
        assert!(unknowns(&folder).is_empty());
    }
}

#[test]
fn a_target_on_the_underlying_exits_where_the_cash_price_rose_that_far() {
    for (leg, high) in [(future(), 321_250), (equity(), 320_250)] {
        let targeted = risked(leg, |risk| risk["target"] = underlying(140));
        assert_eq!(
            exit_of(&ran_in(&sids(), targeted)),
            (HIGH_MS, high - 50, FillReason::Target)
        );
    }
}

#[test]
fn a_trail_on_the_underlying_moves_with_the_cash_price() {
    for (leg, close) in [(future(), 321_140), (equity(), 320_140)] {
        let trailed = risked(leg, |risk| {
            risk["stop_loss"] = underlying(500);
            risk["trailing"] = json!({
                "x": { "type": "underlying", "value_paise": 150 },
                "y": { "type": "underlying", "value_paise": 560 }
            });
        });
        assert_eq!(
            exit_of(&ran_in(&sids(), trailed)),
            (CLOSE_MS, close - 50, FillReason::Trail)
        );
    }
}

#[test]
fn a_day_with_no_cash_candle_judges_no_level_on_the_underlying_and_says_so_once() {
    let held = copied(&sids());
    fs::remove_file(held.path().join(EQUITY)).unwrap();
    let stopped = risked(future(), |risk| {
        risk["stop_loss"] = underlying(100);
        risk["target"] = underlying(100);
    });
    let folder = ran_in(held.path(), stopped);
    assert_eq!(exit_of(&folder).2, FillReason::TimeExit);
    let said = unknowns(&folder);
    assert_eq!(said.len(), 1, "{said:?}");
    let detail: Value = serde_json::from_str(&said[0].detail).unwrap();
    assert_eq!(
        detail["why"],
        "no NSE:M&M-EQ candle in the EQUITY file of 2026-10-29, whose price is the stock's spot"
    );
}

#[test]
fn a_future_with_no_level_on_the_underlying_opens_no_equity_file() {
    let held = copied(&sids());
    let root = held.path();
    let opened = |leg: Value| {
        take(root);
        ran_in(root, leg);
        let read = take(root);
        let equity = read
            .iter()
            .filter(|(path, _)| path.starts_with("1MIN/EQUITY"));
        equity.map(|(_, count)| count.decodes()).sum::<u32>()
    };
    let points = json!({ "type": "points", "value_paise": 5_000 });
    assert_eq!(
        opened(risked(future(), |risk| risk["stop_loss"] = points)),
        0
    );
    let read = opened(risked(future(), |risk| {
        risk["stop_loss"] = underlying(5_000)
    }));
    assert_eq!(read, 1);
}

#[test]
fn a_day_no_leg_opens_says_nothing_of_the_cash_price_its_level_would_have_read() {
    let held = copied(&sids());
    fs::remove_file(held.path().join(EQUITY)).unwrap();
    let leg = risked(future(), |risk| risk["stop_loss"] = underlying(100));
    let mut document = on_a_stock("M&M", json!([leg]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
    let never = "mtm > 99999";
    document["entry"] = json!({ "type": "condition", "expr": never, "max_entries": 1 });
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let (folder, result) = run_document_in(held.path(), &stock_bench(), ("M&M", document), fields);
    assert_eq!(result.unwrap().days_traded, 0);
    assert!(unknowns(&folder).is_empty(), "{:?}", unknowns(&folder));
}

#[test]
fn a_stock_option_whose_level_is_reached_in_its_last_minute_without_a_candle_takes_its_last_trade()
{
    let held = copied(&sids());
    let axis = [310_000, 320_000, 330_000];
    without_candles(&held.path().join(CHAIN), (&axis, 320_000), 2..3);
    let put = risked(option("pe", "PE", "sell"), |risk| {
        risk["target"] = underlying(200)
    });
    let mut document = on_a_stock("M&M", json!([put]));
    document["timing"]["exit_time"] = json!("15:10:00");
    let fields = (ohlc_fields(DAY, DAY), SLIPPAGE);
    let mut bench = stock_bench();
    let mut lot = bench.lot_sizes.last().unwrap().clone();
    (lot.id, lot.underlying) = (905, "M&M".into());
    bench.lot_sizes.push(lot);
    let (folder, result) = run_document_in(held.path(), &bench, ("M&M", document), fields);
    result.unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let exits: Vec<_> = trades
        .iter()
        .map(|t| (t.exit_reason, t.exit_price))
        .collect();
    let place = Place::of_relative(Path::new(CHAIN)).unwrap();
    let chain = read_chain(held.path(), &place).unwrap();
    let last = chain.reading.frames[1].puts[1].close;
    assert_eq!(exits, [(FillReason::Target, Some(last))]);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let said = |kind: &str| -> Vec<(i64, String)> {
        let of_kind = events.iter().filter(|event| event.kind == kind);
        of_kind
            .map(|event| (event.ts, event.detail.clone()))
            .collect()
    };
    let reached = HIGH_MS + 60_000;
    let detail = r#"{"reason":"target","spot_paise":320350}"#;
    assert_eq!(said("exit_awaits_price"), [(reached, detail.to_string())]);
    let unfilled = r#"{"valued":true}"#;
    assert_eq!(said("unfilled_at_close"), [(reached, unfilled.to_string())]);
    let priced = format!(r#"{{"price_paise":{last},"traded_ts":{CLOSE_MS}}}"#);
    assert_eq!(said("priced_at_last_trade"), [(reached, priced)]);
}
