use super::tests::stepped_outcome;
use crate::archive::chain::columns::PriceField;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::backtest::candle_replay::MinuteDay;
use crate::backtest::input::FillModel;
use crate::backtest::ohlc_stock_support::{DAY, future, stock_bench};
use crate::backtest::ohlc_support::on_a_stock;
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::Walked;
use crate::candles::stock_matrix::STOCK_COLUMNS;
use crate::clock::sources::SourceDays;
use crate::spec::series::BarTimeframe;
use crate::tables::{InstrumentKind, LotSizeRow};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use time::macros::date;

const OPEN_MS: u64 = 1_793_245_500_000;
const STEP_MS: u64 = 15_000;
const SPOTS: [i64; 12] = [
    10_000, 10_000, 10_000, 10_000, 10_000, 9_900, 10_100, 10_100, 10_100, 10_100, 10_100, 10_100,
];
const BASIS: i64 = 1_000;
const SLIPPAGE: u32 = 50;

fn matrix(kind: MatrixKind, name: &str) -> MatrixDay {
    let identity = MatrixIdentity {
        kind,
        date: DAY,
        duplicates: 0,
        refused_frames: 0,
    };
    let stamps = (1..=SPOTS.len() as u64).map(|frame| (OPEN_MS + frame * STEP_MS, 0));
    let mut listed = [None; MAX_FUTURES];
    listed[0] = Some(date!(2026 - 11 - 24));
    let names = [name.to_string()];
    let mut assembly =
        MatrixAssembly::new(identity, &names, &STOCK_COLUMNS, stamps, &[Some(listed)]);
    assembly.allocate();
    for (frame, spot) in SPOTS.into_iter().enumerate() {
        for (leg, price) in [(Leg::Spot, spot), (Leg::FutCurrent, spot + BASIS)] {
            assembly.set_price(frame, 0, leg, PriceField::Ltp, Some(price));
        }
    }
    assembly.finish()
}

fn entered(kind: MatrixKind, underlying: Value) -> (i64, i64) {
    let mut json = on_a_stock("M&M", json!([future()]));
    let name = match kind {
        MatrixKind::Stocks => "M&M",
        MatrixKind::IndexFno => "NIFTY",
    };
    json["underlying"] = underlying;
    json["timing"]["entry"] = json!({ "between": ["09:15:00", "09:17:00"] });
    json["timing"]["exit_time"] = json!("09:17:45");
    json["entry"] = json!({
        "type": "condition", "expr": "spot crosses_above 100.5", "max_entries": 1
    });
    let walked = Walked {
        iv: None,
        entry_iv: None,
        grid: FrameGrid::MINUTE,
        path: PathOrder::LowFirst,
    };
    let day = SourceDays::new(DAY, None, vec![matrix(kind, name)]).with_walked(walked);
    let minute = MinuteDay {
        day: Arc::new(day),
        model: FillModel::NextBarOpen.on_candles(SLIPPAGE).unwrap(),
        ticks: None,
        minute_rows: Vec::new(),
        archived_dates: BTreeSet::from([DAY]),
        labels: Vec::new(),
        events: Vec::new(),
        daily: None,
    };
    let mut bench = stock_bench();
    bench.lot_sizes.push(LotSizeRow {
        id: 999,
        underlying: "NIFTY".into(),
        instrument_kind: InstrumentKind::IndexFuture,
        lot_size: 65,
        first_expiry: date!(2026 - 10 - 01),
        verified: true,
    });
    let outcome = stepped_outcome(&bench, &read_only(&json), &minute, BarTimeframe::M1);
    let fill = &outcome.fills[0];
    let frame = (fill.ts as u64 - OPEN_MS) / STEP_MS;
    (frame as i64, fill.fill_price)
}

#[test]
fn a_stock_s_future_with_no_chain_fills_at_its_crossing_and_an_index_s_as_before_at_the_next_frame()
{
    let slipped = i64::from(SLIPPAGE);
    let stock = json!({ "type": "stock", "symbol": "M&M" });
    let index = json!({ "type": "index", "name": "NIFTY" });
    assert_eq!(
        entered(MatrixKind::Stocks, stock),
        (7, 10_050 + BASIS + slipped)
    );
    assert_eq!(
        entered(MatrixKind::IndexFno, index),
        (8, 10_100 + BASIS + slipped)
    );
}
