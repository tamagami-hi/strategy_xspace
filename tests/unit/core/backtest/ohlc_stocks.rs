use crate::backtest::input::RunError;
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, future, option, run, run_document, run_slipping,
    sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, candles, ohlc_fields, on_a_stock};
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW, INSTRUMENTS_FILE, Instruments};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::catalogue::build::Query;
use crate::catalogue::candles::{CandleInputs, stock_candle_catalogue};
use crate::exchange::Exchange;
use crate::registry::candles::register_candles;
use crate::registry::key::Key;
use crate::registry::writer::RegistryWriter;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::table::read_table;
use crate::results::view::{VIEW_DIR, ViewDay};
use crate::tables::{ChargeRow, InstrumentKind};
use serde_json::{Value, json};
use time::macros::date;

#[test]
fn a_stock_s_future_and_equity_fill_at_the_next_frame_of_their_own_candles() {
    let bench = stock_bench();
    let (folder, result) = run(
        &bench,
        "M&M",
        json!([future(), equity()]),
        ohlc_fields(DAY, DAY),
    );
    result.unwrap();
    let mut seen = fills_of(&folder);
    seen.sort_by_key(|fill| (fill.2, fill.0));
    assert_eq!(
        seen,
        [
            (0, Side::Buy, ENTRY_MS, 321_100 + 50, 200),
            (1, Side::Buy, ENTRY_MS, 320_100 + 50, 1),
            (0, Side::Sell, EXIT_MS, 321_200 - 50, 200),
            (1, Side::Sell, EXIT_MS, 320_200 - 50, 1),
        ]
    );
}

#[test]
fn a_stock_s_future_on_bse_fills_under_its_bse_key_and_pays_bse_s_charges() {
    let mut bench = stock_bench();
    bench.charges.push(ChargeRow {
        id: 960,
        exchange: Exchange::Bse,
        rate_ppb: 0,
        ..bench.charges[1].clone()
    });
    let (folder, result) = run(&bench, "INFY", json!([future()]), ohlc_fields(DAY, DAY));
    assert_eq!(result.unwrap().days_traded, 1);
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    let key = Key::StockFuture {
        symbol: "INFY".into(),
        expiry: date!(2026 - 11 - 26),
        exchange: Exchange::Bse,
    };
    let id = bench.registry.id(&key).unwrap();
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.security_id, fill.fill_price, fill.quantity))
        .collect();
    assert_eq!(seen, [(id, 321_100 + 50, 400), (id, 321_200 - 50, 400)]);
    for fill in &fills {
        assert_eq!(fill.charges.exchange_txn, Some(0), "{}", fill.fill_id);
    }
    let base = folder
        .path()
        .join(ANALYSIS_DIR)
        .join(BASE_VIEW)
        .join(VIEW_DIR);
    let viewed: Vec<ViewDay> = read_table(&base.join(DAILY_FILE)).unwrap();
    let run: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(viewed[0].day.charges, run[0].charges);
    assert!(run[0].charges.is_some());
    let text = std::fs::read(folder.path().join(INSTRUMENTS_FILE)).unwrap();
    let carried: Instruments = serde_json::from_slice(&text).unwrap();
    let elsewhere = carried.charged_elsewhere(Exchange::Nse);
    assert_eq!(
        elsewhere.into_iter().collect::<Vec<_>>(),
        [(id, Exchange::Bse)]
    );
}

#[test]
fn a_stock_future_with_no_registered_id_leaves_its_day_out_naming_the_contract() {
    let mut bench = stock_bench();
    let without = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(without.path()).unwrap();
    let registered = tempfile::tempdir().unwrap();
    for folder in ["CHAIN", "EQUITY", "FNO"] {
        copy_tree(
            &sids().join("1MIN").join(folder),
            &registered.path().join("1MIN").join(folder),
        );
    }
    register_candles(registered.path(), &mut writer).unwrap();
    bench.registry = writer.registry().clone();
    let (folder, result) = run(&bench, "INFY", json!([future()]), ohlc_fields(DAY, DAY));
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 0);
    let left: Vec<_> = summary
        .left_out
        .iter()
        .map(|left| (left.date, left.status.as_str()))
        .collect();
    assert_eq!(left, [(DAY, "unregistered")]);
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(days[0].status, DayStatus::NoData);
    let detail = &summary.left_out[0].detail;
    assert!(
        detail.contains("FUT:BFO:INFY:2026-11-26") && detail.contains("SID-7"),
        "{detail}"
    );
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    assert!(fills.is_empty());
}

fn copy_tree(from: &std::path::Path, into: &std::path::Path) {
    std::fs::create_dir_all(into).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = into.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy_tree(&entry.path(), &target),
            false => drop(std::fs::copy(entry.path(), target).unwrap()),
        }
    }
}

#[test]
fn a_stock_s_options_fill_on_its_candle_chain_by_its_own_lot_and_ids() {
    let bench = stock_bench();
    let legs = json!([option("pe", "PE", "sell"), option("ce", "CE", "buy")]);
    let (folder, result) = run(&bench, "INFY", legs, ohlc_fields(DAY, DAY));
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    let mut seen = fills_of(&folder);
    seen.sort_by_key(|fill| (fill.2, fill.0));
    assert_eq!(
        seen,
        [
            (0, Side::Sell, ENTRY_MS, 1_990 - 50, 400),
            (1, Side::Buy, ENTRY_MS, 8_010 + 50, 400),
            (0, Side::Buy, EXIT_MS, 1_980 + 50, 400),
            (1, Side::Sell, EXIT_MS, 8_020 - 50, 400),
        ]
    );
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    let ids: Vec<String> = fills
        .iter()
        .map(|fill| bench.registry.key(fill.security_id).unwrap().spelling())
        .collect();
    assert_eq!(
        ids,
        [
            "OPT:NFO:INFY:2026-11-24:150000:PE",
            "OPT:NFO:INFY:2026-11-24:150000:CE",
            "OPT:NFO:INFY:2026-11-24:150000:PE",
            "OPT:NFO:INFY:2026-11-24:150000:CE",
        ]
    );
    assert!(fills.iter().all(|fill| fill.lot_size == 400));
    assert_eq!(
        summary.rows.lot_sizes.iter().copied().collect::<Vec<_>>(),
        [904]
    );
}

#[test]
fn a_stock_option_sale_floors_at_five_paise_on_candles() {
    let bench = stock_bench();
    let legs = json!([option("pe", "PE", "sell")]);
    let (folder, result) = run_slipping(&bench, ("INFY", legs), ohlc_fields(DAY, DAY), 2_000);
    result.unwrap();
    let prices: Vec<(Side, i64)> = fills_of(&folder)
        .into_iter()
        .map(|fill| (fill.1, fill.3))
        .collect();
    assert_eq!(prices, [(Side::Sell, 5), (Side::Buy, 1_980 + 2_000)]);
}

#[test]
fn a_stock_option_with_no_lot_row_is_refused_naming_its_kind_and_expiry() {
    let mut bench = stock_bench();
    bench
        .lot_sizes
        .retain(|row| row.instrument_kind != InstrumentKind::StockOption);
    let legs = json!([option("pe", "PE", "sell")]);
    let (_folder, result) = run(&bench, "INFY", legs, ohlc_fields(DAY, DAY));
    let RunError::NotBacktestable(reasons) = result.unwrap_err() else {
        panic!("not refused by the catalogue");
    };
    let named: Vec<(&str, Option<&str>, &str)> = reasons
        .iter()
        .map(|reason| (reason.code, reason.instrument, reason.message.as_str()))
        .collect();
    assert_eq!(
        named,
        [(
            "no_lot_size",
            Some("options"),
            "no stock_option lot size of INFY applies to the contract expiring on 2026-11-24"
        )]
    );
}

#[test]
fn a_stock_option_run_reads_an_indicator_on_its_chain_s_spot() {
    let bench = stock_bench();
    let root = sids();
    let mut json = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    json["exit_conditions"] = json!([{ "exit": "all", "expr": "spot < ema(spot, 90m)" }]);
    let document = read_only(&json);
    let fields = ohlc_fields(DAY, DAY);
    let inputs = CandleInputs {
        root: &root,
        timeframe: crate::candles::names::Timeframe::MINUTE,
        lot_sizes: &bench.lot_sizes,
        charges: &bench.charges,
        sessions: &bench.sessions,
    };
    let query = Query {
        from: Some(DAY),
        to: Some(DAY),
        include_untrusted_days: false,
    };
    let catalogue = stock_candle_catalogue(&inputs, "INFY", &query, 0);
    let candles = candles(&root, PathOrder::Colour);
    let (_folder, result) = bench.run_with_catalogue(&document, fields, &candles, &catalogue);
    assert_eq!(result.unwrap().days_traded, 1);
}

#[test]
fn a_stock_s_candle_entry_names_every_instrument_its_minutes_hold_in_the_range() {
    let bench = stock_bench();
    let root = sids();
    let inputs = CandleInputs {
        root: &root,
        timeframe: crate::candles::names::Timeframe::MINUTE,
        lot_sizes: &bench.lot_sizes,
        charges: &bench.charges,
        sessions: &bench.sessions,
    };
    let query = Query {
        from: Some(DAY),
        to: Some(DAY),
        include_untrusted_days: false,
    };
    let catalogue = stock_candle_catalogue(&inputs, "INFY", &query, 0);
    let entry = &catalogue.underlyings[0];
    let held: Vec<&str> = entry
        .instruments
        .iter()
        .filter(|found| found.first_date.is_some())
        .map(|found| found.instrument)
        .collect();
    assert!(held.contains(&"options"), "{held:?}");
    assert_eq!(entry.minute_instruments, held);
}

#[test]
fn a_stock_option_held_overnight_on_candles_carries_past_its_day_s_close() {
    let bench = stock_bench();
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    document["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    document["timing"]["exit_time"] = Value::Null;
    document["timing"]["no_reentry_after"] = Value::Null;
    let fields = ohlc_fields(DAY, DAY);
    let (folder, result) = run_document(&bench, ("INFY", document), fields, SLIPPAGE);
    assert_eq!(result.unwrap().days_traded, 1);
    assert_eq!(
        fills_of(&folder),
        [(0, Side::Sell, ENTRY_MS, 1_990 - 50, 400)]
    );
}

fn reading(change: impl FnOnce(&mut Value)) -> u32 {
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    change(&mut document);
    let fields = ohlc_fields(DAY, DAY);
    let (_folder, result) = run_document(&stock_bench(), ("INFY", document), fields, SLIPPAGE);
    result.unwrap().days_traded
}

#[test]
fn a_stock_option_strategy_enters_on_its_chain_s_straddle_vwap() {
    let entering = |condition: &str| {
        reading(|document| {
            document["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
            document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
        })
    };
    assert_eq!(
        entering(r#"straddle("atm") > 0.5 * straddle_vwap("atm")"#),
        1
    );
    assert_eq!(entering(r#"straddle("atm") > 2 * straddle_vwap("atm")"#), 0);
}

#[test]
fn a_stock_option_strategy_reads_india_vix_from_its_chain_file() {
    let mut document = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    document["filters"]["vix"] = json!({ "op": "above", "value_x100": 1_100, "at": "entry" });
    let fields = ohlc_fields(DAY, DAY);
    let (folder, result) = run_document(&stock_bench(), ("INFY", document), fields, SLIPPAGE);
    assert_eq!(result.unwrap().days_traded, 1);
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let vix: Vec<_> = days
        .iter()
        .map(|day| (day.vix_open, day.vix_entry, day.vix_close))
        .collect();
    assert_eq!(vix, [(Some(1_250), Some(1_290), Some(1_292))]);
}
