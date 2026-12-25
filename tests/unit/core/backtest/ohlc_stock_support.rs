use crate::backtest::candle::CandleRun;
use crate::backtest::input::{RunError, RunFields, RunSummary};
use crate::backtest::ohlc_support::{OhlcBench, SLIPPAGE, candles, leg, on_a_stock};
use crate::backtest::support::read_only;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::support::candle_fixtures;
use crate::catalogue::build::Query;
use crate::catalogue::candles::{CandleInputs, ReadExpiry, stock_candle_catalogue};
use crate::catalogue::object::Catalogue;
use crate::exchange::Exchange;
use crate::results::fills::{FILLS_FILE, Fill, Side};
use crate::results::table::read_table;
use crate::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, LotSizeRow,
    RiskFreeRateRow, Segment, SessionRow,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::macros::{date, time};

pub const DAY: time::Date = date!(2026 - 10 - 29);

pub fn sids() -> PathBuf {
    candle_fixtures().join("SIDS")
}

pub fn stock_bench() -> OhlcBench {
    let mut bench = OhlcBench::new();
    bench.sessions.push(SessionRow {
        id: 801,
        exchange: Exchange::Nse,
        segment: Segment::Cm,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: true,
        on_date: None,
    });
    for (id, symbol, kind, lot_size) in [
        (901, "M&M", InstrumentKind::StockFuture, 200),
        (902, "M&M", InstrumentKind::Equity, 1),
        (903, "INFY", InstrumentKind::StockFuture, 400),
        (904, "INFY", InstrumentKind::StockOption, 400),
    ] {
        bench.lot_sizes.push(LotSizeRow {
            id,
            underlying: symbol.into(),
            instrument_kind: kind,
            lot_size,
            first_expiry: date!(2026 - 10 - 01),
            verified: true,
        });
    }
    for (id, kind) in [
        (950, InstrumentKind::StockOption),
        (951, InstrumentKind::StockFuture),
        (952, InstrumentKind::EquityIntraday),
        (953, InstrumentKind::EquityDelivery),
    ] {
        bench.charges.push(ChargeRow {
            id,
            exchange: Exchange::Nse,
            instrument_kind: kind,
            component: ChargeComponent::ExchangeTxn,
            side: ChargeSide::Both,
            basis: ChargeBasis::Turnover,
            rate_ppb: 1_000_000,
            applies_to: None,
            effective_from: date!(2024 - 10 - 01),
            verified: true,
        });
    }
    bench
}

pub fn rated_stock_bench() -> OhlcBench {
    let mut bench = stock_bench();
    bench.rates.push(RiskFreeRateRow {
        id: 981,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 52_500_000,
    });
    bench
}

pub fn run(
    bench: &OhlcBench,
    symbol: &str,
    legs: Value,
    fields: RunFields,
) -> (TempDir, Result<RunSummary, RunError>) {
    run_slipping(bench, (symbol, legs), fields, SLIPPAGE)
}

pub fn run_slipping(
    bench: &OhlcBench,
    (symbol, legs): (&str, Value),
    fields: RunFields,
    slippage_paise: u32,
) -> (TempDir, Result<RunSummary, RunError>) {
    let document = on_a_stock(symbol, legs);
    run_document(bench, (symbol, document), fields, slippage_paise)
}

pub fn run_document(
    bench: &OhlcBench,
    (symbol, document): (&str, Value),
    fields: RunFields,
    slippage_paise: u32,
) -> (TempDir, Result<RunSummary, RunError>) {
    run_document_in(&sids(), bench, (symbol, document), (fields, slippage_paise))
}

pub fn run_document_in(
    root: &Path,
    bench: &OhlcBench,
    (symbol, document): (&str, Value),
    (fields, slippage_paise): (RunFields, u32),
) -> (TempDir, Result<RunSummary, RunError>) {
    let candles = CandleRun {
        slippage_paise,
        ..candles(root, PathOrder::Adverse)
    };
    let inputs = CandleInputs {
        root,
        timeframe: crate::candles::names::Timeframe::MINUTE,
        lot_sizes: &bench.lot_sizes,
        charges: &bench.charges,
        sessions: &bench.sessions,
        expiries: &ReadExpiry,
    };
    let query = Query {
        from: Some(fields.date_from),
        to: Some(fields.date_to),
        include_untrusted_days: false,
    };
    let catalogue = stock_candle_catalogue(&inputs, symbol, &query, 0);
    let document = read_only(&document);
    bench.run_with_catalogue(&document, fields, &candles, &catalogue)
}

pub fn future() -> Value {
    leg(
        "fut",
        json!({ "type": "future", "slot": "current" }),
        "buy",
        Value::Null,
    )
}

pub fn equity() -> Value {
    leg("eq", json!({ "type": "equity" }), "buy", Value::Null)
}

pub fn fills_of(folder: &TempDir) -> Vec<(u16, Side, i64, i64, i64)> {
    let fills = read_table::<Fill>(&folder.path().join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|fill| (fill.leg, fill.side, fill.ts, fill.fill_price, fill.quantity))
        .collect()
}

pub const ENTRY_MS: i64 = 1_793_245_500_000 + 75_000;
pub const EXIT_MS: i64 = ENTRY_MS + 60_000;

pub fn option(id: &str, side: &str, action: &str) -> Value {
    let strike = json!({ "type": "strike_type", "selection": "ATM" });
    leg(
        id,
        json!({ "type": "option", "side": side }),
        action,
        strike,
    )
}

pub fn stock_catalogue(bench: &OhlcBench, root: &Path, fields: &RunFields) -> Catalogue {
    stock_catalogue_of("INFY", bench, root, fields)
}

pub fn stock_catalogue_of(
    symbol: &str,
    bench: &OhlcBench,
    root: &Path,
    fields: &RunFields,
) -> Catalogue {
    let inputs = CandleInputs {
        root,
        timeframe: Timeframe::MINUTE,
        lot_sizes: &bench.lot_sizes,
        charges: &bench.charges,
        sessions: &bench.sessions,
        expiries: &ReadExpiry,
    };
    let query = Query {
        from: Some(fields.date_from),
        to: Some(fields.date_to),
        include_untrusted_days: false,
    };
    stock_candle_catalogue(&inputs, symbol, &query, 0)
}
