use super::{TUESDAY, held, held_week, to_expiry};
use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_stock_support::{DAY, equity, future, option, run, stock_bench};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::exchange::Exchange;
use crate::spec::document::Document;
use crate::tables::ChargeRow;
use serde_json::{Value, json};

fn recorded(name: &str, document: &Document, to: time::Date, run: &CandleRun<'_>) {
    let bench = OhlcBench::new();
    let (folder, result) = bench.run(document, ohlc_fields(MONDAY, to), run);
    result.unwrap();
    check(name, &of_folder(folder.path(), &bench.registry));
}

fn on_the_stock(name: &str, bench: &OhlcBench, symbol: &str, legs: Value) {
    let (folder, result) = run(bench, symbol, legs, ohlc_fields(DAY, DAY));
    result.unwrap();
    check(name, &of_folder(folder.path(), &bench.registry));
}

#[test]
fn ohlc_put_credit_equals_its_golden() {
    let root = run_week();
    let run = candles(&root, PathOrder::Adverse);
    recorded("ohlc_put_credit", &read_only(&put_credit()), FRIDAY, &run);
}

#[test]
fn ohlc_btst_equals_its_golden() {
    let document = held(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |document| document["filters"]["weekdays"] = json!(["mon"]),
    );
    let root = run_week();
    let run = candles(&root, PathOrder::Adverse);
    recorded("ohlc_btst", &document, TUESDAY, &run);
}

#[test]
fn ohlc_positional_equals_its_golden() {
    let root = held_week();
    let run = candles(&root, PathOrder::Adverse);
    recorded("ohlc_positional", &to_expiry(), TUESDAY, &run);
}

#[test]
fn ohlc_stock_future_equity_equals_its_golden() {
    let legs = json!([future(), equity()]);
    on_the_stock("ohlc_stock_future_equity", &stock_bench(), "M&M", legs);
}

#[test]
fn ohlc_stock_bse_future_equals_its_golden() {
    let mut bench = stock_bench();
    bench.charges.push(ChargeRow {
        id: 960,
        exchange: Exchange::Bse,
        rate_ppb: 0,
        ..bench.charges[1].clone()
    });
    on_the_stock("ohlc_stock_bse_future", &bench, "INFY", json!([future()]));
}

#[test]
fn ohlc_stock_options_equals_its_golden() {
    let legs = json!([option("pe", "PE", "sell"), option("ce", "CE", "buy")]);
    on_the_stock("ohlc_stock_options", &stock_bench(), "INFY", legs);
}
