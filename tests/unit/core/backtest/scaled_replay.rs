use super::tests::{Ran, stepped};
use crate::backtest::RunError;
use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::input::FillModel;
use crate::backtest::ohlc_stock_support::{
    equity, future, option, rated_stock_bench, stock_catalogue_of,
};
use crate::backtest::ohlc_support::{OhlcBench, candles, ohlc_fields, on_a_stock};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::scaled_days::{Scaled, write_chain, write_day, write_futures};
use crate::results::daily::DAILY_FILE;
use crate::results::events::EVENTS_FILE;
use crate::results::fills::FILLS_FILE;
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use crate::splits::{SplitKind, StockSplit};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const STOCK: &str = "INFY";
const DAY: Date = date!(2026 - 11 - 19);
const NOVEMBER: Date = date!(2026 - 11 - 24);
const DECEMBER: Date = date!(2026 - 12 - 29);
const HELD: i64 = 148_853;
const FUTURE: i64 = 297_900;
const LABEL: &str =
    "INFY's share prices are put back as traded on 1 day: × 2, before its 1:1 bonus of 2026-11-30";

fn bonus() -> StockSplit {
    StockSplit {
        id: 1,
        symbol: STOCK.into(),
        first_day: date!(2026 - 11 - 30),
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Bonus),
        confirmed: true,
        event: None,
    }
}

fn root(expiry: Date) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let day = Scaled {
        date: DAY,
        cash: HELD,
        future: None,
        chain: None,
    };
    write_day(root.path(), STOCK, &day);
    write_futures(root.path(), STOCK, DAY, &[(expiry, FUTURE, 0)]);
    let strikes: Vec<i64> = (0..=62).map(|step| 244_000 + step * 2_000).collect();
    let chain = (expiry, &strikes[..], 5_000);
    write_chain(root.path(), STOCK, (DAY, HELD), chain);
    root
}

fn watched(bench: &OhlcBench, document: &Document, root: &TempDir) -> Result<MinuteDay, RunError> {
    let rows = [bonus()];
    let ask = MinuteAsk {
        document,
        candles: candles(root.path(), PathOrder::Adverse),
        bar: Some(BarTimeframe::M1),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: DAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &rows,
    };
    minute_day(&ask, None, &AtomicBool::new(false))
}

#[test]
fn a_day_before_a_split_stepped_gives_its_run_on_the_scale_it_traded_at() {
    let (mut bench, root) = (rated_stock_bench(), root(NOVEMBER));
    let own = bench.lot_sizes.iter().find(|row| row.underlying == STOCK);
    let shares = crate::tables::LotSizeRow {
        id: 990,
        instrument_kind: crate::tables::InstrumentKind::Equity,
        lot_size: 1,
        ..own.unwrap().clone()
    };
    bench.lot_sizes.push(shares);
    for legs in [
        json!([option("ce", "CE", "sell"), option("pe", "PE", "sell")]),
        json!([equity(), future()]),
    ] {
        let document = read_only(&on_a_stock(STOCK, legs));
        let fields = ohlc_fields(DAY, DAY);
        let catalogue = stock_catalogue_of(STOCK, &bench, root.path(), &fields);
        let catalogue = catalogue.with_splits(&[bonus()]);
        let candles = candles(root.path(), PathOrder::Adverse);
        let (folder, summary) = bench.run_with_catalogue(&document, fields, &candles, &catalogue);
        let labels = summary.unwrap().metrics.labels;
        let read = |file: &str| folder.path().join(file);
        let ran: Ran = (
            read_table(&read(FILLS_FILE)).unwrap(),
            read_table(&read(EVENTS_FILE)).unwrap(),
            read_table(&read(DAILY_FILE)).unwrap(),
        );
        let minute = watched(&bench, &document, &root).unwrap();
        assert_eq!(minute.labels[0], LABEL);
        assert!(minute.labels.iter().all(|label| labels.contains(label)));
        let replayed = stepped(&bench, &document, &minute, BarTimeframe::M1);
        assert_eq!(replayed, ran);
        assert_eq!(replayed.2[0].spot_open, Some(2 * HELD));
        assert_eq!(replayed.0.len(), 4);
    }
}

#[test]
fn a_day_whose_contract_lives_through_the_split_is_refused_by_its_reason() {
    let (bench, root) = (rated_stock_bench(), root(DECEMBER));
    let document = read_only(&on_a_stock(STOCK, json!([future()])));
    let Err(RunError::NotBacktestable(reasons)) = watched(&bench, &document, &root) else {
        panic!("the split's own month is refused");
    };
    assert_eq!(reasons[0].code, "before_split");
    let words = "INFY: before its 1:1 bonus of 2026-11-30; its shares, futures and options are on two price scales";
    assert_eq!(reasons[0].message, words);
    let options = read_only(&on_a_stock(STOCK, json!([option("ce", "CE", "sell")])));
    let Err(RunError::NotBacktestable(reasons)) = watched(&bench, &options, &root) else {
        panic!("its options are refused as its future is");
    };
    assert_eq!(reasons[0].message, words);
}
