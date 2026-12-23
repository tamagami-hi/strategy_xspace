use crate::backtest::input::RunError;
use crate::backtest::ohlc_stock_support::{
    DAY, ENTRY_MS, EXIT_MS, equity, fills_of, future, option, run, run_document, run_slipping,
    sids, stock_bench,
};
use crate::backtest::ohlc_support::{SLIPPAGE, candles, ohlc_fields, on_a_stock};
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::catalogue::build::Query;
use crate::catalogue::candles::{CandleInputs, ReadExpiry, stock_candle_catalogue};
use crate::costs::support::seed_rows::stock_seed_rows;
use crate::exchange::Exchange;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::table::read_table;
use crate::results::view::{VIEW_DIR, ViewDay};
use crate::tables::{ChargeRow, InstrumentKind};
use serde_json::{Value, json};

const BSE_FUTURE: &str = "SFUT:BFO:INFY:2026-11-26";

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
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.key.to_string(), fill.fill_price, fill.quantity))
        .collect();
    let key = || BSE_FUTURE.to_string();
    assert_eq!(
        seen,
        [(key(), 321_100 + 50, 400), (key(), 321_200 - 50, 400)]
    );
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
    assert!(!folder.path().join("instruments.json").exists());
}

#[test]
fn a_stock_future_trades_on_a_day_with_no_key_table() {
    let bench = stock_bench();
    let (folder, result) = run(&bench, "INFY", json!([future()]), ohlc_fields(DAY, DAY));
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    assert!(summary.left_out.is_empty());
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert_eq!(days[0].status, DayStatus::Traded);
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    let keys: Vec<String> = fills.iter().map(|fill| fill.key.to_string()).collect();
    assert_eq!(keys, [BSE_FUTURE; 2]);
}

#[test]
fn a_stock_s_options_fill_on_its_candle_chain_by_its_own_lot_and_keys() {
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
    let keys: Vec<String> = fills.iter().map(|fill| fill.key.to_string()).collect();
    assert_eq!(
        keys,
        [
            "SOPT:NFO:INFY:2026-11-24:150000:PE",
            "SOPT:NFO:INFY:2026-11-24:150000:CE",
            "SOPT:NFO:INFY:2026-11-24:150000:PE",
            "SOPT:NFO:INFY:2026-11-24:150000:CE",
        ]
    );
    assert!(fills.iter().all(|fill| fill.lot_size == 400));
    assert_eq!(
        summary.rows.lot_sizes.iter().copied().collect::<Vec<_>>(),
        [904]
    );
}

#[test]
fn a_stock_run_is_accepted_on_the_seeded_rows_and_pays_the_trading_stamp_duty() {
    let mut bench = stock_bench();
    bench.charges = stock_seed_rows();
    for (symbol, leg, stamp_ppb) in [
        ("M&M", future(), 20_000),
        ("INFY", future(), 20_000),
        ("INFY", option("pe", "PE", "buy"), 30_000),
    ] {
        let (folder, result) = run(&bench, symbol, json!([leg]), ohlc_fields(DAY, DAY));
        assert!(result.is_ok(), "{symbol} {result:?}");
        let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
        let bought = fills.iter().find(|fill| fill.side == Side::Buy).unwrap();
        let turnover = i128::from(bought.fill_price * bought.quantity);
        assert_eq!(bought.charges.stamp_duty, Some(turnover * stamp_ppb));
    }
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
        expiries: &ReadExpiry,
    };
    let query = Query {
        from: Some(DAY),
        to: Some(DAY),
        include_untrusted_days: false,
    };
    let catalogue = stock_candle_catalogue(&inputs, "INFY", &query, 0);
    let candles = candles(&root, PathOrder::Adverse);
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
        expiries: &ReadExpiry,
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
            document["timing"] = json!({
                "entry": { "between": ["09:15:00", "09:17:30"] },
                "exit_time": "09:18:00",
                "no_reentry_after": "09:18:00"
            });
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
fn a_stock_option_on_m_and_m_runs_on_candles() {
    let mut bench = stock_bench();
    bench.lot_sizes.push(crate::tables::LotSizeRow {
        id: 905,
        underlying: "M&M".into(),
        instrument_kind: InstrumentKind::StockOption,
        lot_size: 700,
        first_expiry: time::macros::date!(2026 - 10 - 01),
        verified: true,
    });
    let legs = json!([option("ce", "CE", "buy")]);
    let (folder, result) = run(&bench, "M&M", legs, ohlc_fields(DAY, DAY));
    let summary = result.unwrap();
    assert_eq!(summary.days_traded, 1);
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    let keys: Vec<String> = fills.iter().map(|fill| fill.key.to_string()).collect();
    assert_eq!(
        keys,
        [
            "SOPT:NFO:M&M:2026-11-24:320000:CE",
            "SOPT:NFO:M&M:2026-11-24:320000:CE",
        ]
    );
    assert!(fills.iter().all(|fill| fill.lot_size == 700));
}
