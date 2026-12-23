use super::{HybridBench, hybrid_fields};
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{Cell, cell_frame, named, write_day_file};
use crate::backtest::ohlc_support::{MONDAY, OhlcBench, put_credit, run_week};
use crate::backtest::support::read_only;
use crate::clock::unix_second;
use crate::greeks::frame_pricing;
use crate::results::entry_iv::read_entry_ivs;
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use crate::view::View;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;
use time::Date;
use time::macros::{date, time};

const TUESDAY: Date = date!(2026 - 07 - 28);
const SPOT: i64 = 2_500_000;
const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 55_000_000,
};

fn per_second_day(day: Date, time_value: i64) -> TempDir {
    let clocks = [
        time!(09:15),
        time!(09:15:01),
        time!(09:15:02),
        time!(09:15:03),
        time!(09:20),
        time!(09:20:01),
        time!(15:00),
        time!(15:00:01),
    ];
    let quoted = |inside: i64| {
        let ltp = inside.max(0) + time_value;
        Cell {
            ltp,
            oi: 4_000,
            volume: 900,
            bid: ltp - 10,
            ask: ltp + 10,
        }
    };
    let strikes = (-5..=5).map(|k| SPOT + k * 5_000);
    let rows: Vec<(i64, Cell, Cell)> = strikes
        .map(|strike| (strike, quoted(SPOT - strike), quoted(strike - SPOT)))
        .collect();
    let frames: Vec<Vec<u8>> = clocks
        .iter()
        .map(|clock| cell_frame(unix_second(day, *clock) * 1_000, SPOT, &rows))
        .collect();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    let root = tempfile::tempdir().unwrap();
    let (date, expiry) = (day.to_string(), TUESDAY.to_string());
    write_day_file(root.path(), "NIFTY", &date, &expiry, &records);
    root
}

fn stopped_and_back_in() -> Document {
    let mut json = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "15:00:00" });
    json["timing"]["exit_time"] = Value::Null;
    json["timing"]["no_reentry_after"] = Value::Null;
    json["overall_risk"] = Value::Null;
    let mut leg = json["legs"][0].clone();
    leg["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
    leg["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    json["legs"] = json!([leg]);
    read_only(&json)
}

fn reentered(archive: &Path) -> (Vec<(Date, FillReason)>, i64, Option<f64>) {
    let mut candles = OhlcBench::new();
    candles.archive = archive.to_path_buf();
    candles.rates = vec![RATE];
    let bench = HybridBench {
        candles,
        archive: archive.to_path_buf(),
        root: run_week(),
    };
    let (folder, result) = bench.run(&stopped_and_back_in(), hybrid_fields(MONDAY, TUESDAY));
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let again = fills.iter().find(|fill| fill.reason == FillReason::ReEntry);
    let again = again.unwrap();
    let kept = read_entry_ivs(folder.path()).unwrap();
    let kept = kept.iter().find(|row| row.fill_id == again.fill_id);
    let seen = fills.iter().map(|fill| (fill.date, fill.reason)).collect();
    (seen, again.ts, kept.unwrap().atm_iv)
}

fn stopped_on_the_second_day() -> [(Date, FillReason); 4] {
    [
        (MONDAY, FillReason::Entry),
        (TUESDAY, FillReason::StopLoss),
        (TUESDAY, FillReason::ReEntry),
        (TUESDAY, FillReason::TimeExit),
    ]
}

#[test]
fn a_position_held_from_seconds_into_a_candle_day_re_enters_on_the_candles() {
    let archive = per_second_day(MONDAY, 4_000);
    let (seen, _, atm_iv) = reentered(archive.path());
    assert_eq!(seen, stopped_on_the_second_day());
    assert_eq!(atm_iv, None);
}

#[test]
fn a_position_held_from_candles_into_a_per_second_day_reads_that_day_s_quotes() {
    let archive = per_second_day(TUESDAY, 10_500);
    let (seen, ts, atm_iv) = reentered(archive.path());
    assert_eq!(seen, stopped_on_the_second_day());
    let day = DayColumns::open(archive.path(), named("NIFTY"), TUESDAY, &WIRE_ORDER).unwrap();
    let mut view = View::new(Arc::new(day));
    view.advance((ts / 1_000) as u64);
    let chain = view.latest().unwrap();
    let sessions = OhlcBench::new().sessions;
    let mid = frame_pricing(&chain, &[RATE], &sessions)
        .unwrap()
        .atm_iv(&chain);
    assert!(mid.is_some());
    assert_eq!(atm_iv, mid);
}
