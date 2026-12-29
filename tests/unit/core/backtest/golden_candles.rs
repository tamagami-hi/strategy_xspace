use super::{TUESDAY, held, held_week, to_expiry};
use crate::backtest::candle::CandleRun;
use crate::backtest::ohlc_stock_support::{DAY, equity, future, option, run, stock_bench};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::golden::{check, of_folder};
use crate::backtest::support::read_only;
use crate::candles::delta::DeltaForm;
use crate::candles::iv::{EntryIvForm, IvForm};
use crate::candles::path::PathOrder;
use crate::exchange::Exchange;
use crate::spec::document::Document;
use crate::tables::{ChargeRow, RiskFreeRateRow};
use serde_json::{Value, json};
use time::macros::date;

fn recorded(name: &str, document: &Document, to: time::Date, run: &CandleRun<'_>) {
    let bench = OhlcBench::new();
    let (folder, result) = bench.run(document, ohlc_fields(MONDAY, to), run);
    result.unwrap();
    check(name, &of_folder(folder.path()));
}

fn on_the_stock(name: &str, bench: &OhlcBench, symbol: &str, legs: Value) {
    let (folder, result) = run(bench, symbol, legs, ohlc_fields(DAY, DAY));
    result.unwrap();
    check(name, &of_folder(folder.path()));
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

fn reading_iv_and_delta() -> Document {
    let mut json = put_credit();
    json["overall_risk"] = Value::Null;
    json["timing"]["entry"] = json!({ "between": ["09:25:00", "14:30:00"] });
    let gate = "(atm_iv > 0.1205 or (atm_iv > 0.0615 and atm_iv < 0.1))";
    let entry = format!("{gate} and spot > ago(spot, 3m)");
    json["entry"] = json!({ "type": "condition", "expr": entry, "max_entries": 3 });
    json["exit_conditions"] =
        json!([{ "exit": "all", "expr": "atm_iv > 0.0616 and spot < ago(spot, 2m)" }]);
    for (leg, target) in [(0, 0.45), (1, 0.2)] {
        json["legs"][leg]["strike"] = json!({ "type": "closest_delta", "target": target });
    }
    json["legs"][0]["risk"]["stop_loss"] = json!({ "type": "delta", "value": 0.6 });
    read_only(&json)
}

fn on_forms(iv: IvForm, delta: DeltaForm, entry_iv: Option<EntryIvForm>) -> Value {
    let root = run_week();
    let mut bench = OhlcBench::new();
    bench.rates = vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 65_000_000,
    }];
    let run = CandleRun {
        iv: Some(iv),
        delta,
        entry_iv,
        ..candles(&root, PathOrder::Adverse)
    };
    let fields = ohlc_fields(MONDAY, FRIDAY);
    let (folder, result) = bench.run(&reading_iv_and_delta(), fields, &run);
    result.unwrap();
    of_folder(folder.path())
}

#[test]
fn a_run_deciding_on_the_iv_and_the_delta_of_its_form_equals_its_golden() {
    let fyers = on_forms(IvForm::Fyers, DeltaForm::Fyers, None);
    let ours = on_forms(IvForm::Black76, DeltaForm::Black76, None);
    check("ohlc_reads_fyers", &fyers);
    check("ohlc_reads_black76", &ours);
    for (read, form) in [(&fyers, "fyers"), (&ours, "black76")] {
        let fills = read["fills"].as_array().unwrap();
        assert!(fills.len() >= 12, "{form}: {}", fills.len());
    }
    assert_ne!(
        fyers["fills"], ours["fills"],
        "the two forms must decide apart"
    );
}

#[test]
fn whose_iv_is_kept_at_an_entry_moves_nothing_of_a_run_that_decides_on_iv_and_delta() {
    for kept in [EntryIvForm::Own, EntryIvForm::Fyers].map(Some) {
        let fyers = on_forms(IvForm::Fyers, DeltaForm::Fyers, kept);
        check("ohlc_reads_fyers", &fyers);
        let ours = on_forms(IvForm::Black76, DeltaForm::Black76, kept);
        check("ohlc_reads_black76", &ours);
    }
}
