use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::ohlc_stock_support::{DAY, option, run_document_in, sids, stock_bench};
use crate::backtest::ohlc_support::{
    MONDAY, OhlcBench, SLIPPAGE, WEDNESDAY, candles, ohlc_fields, on_a_stock, put_credit, run_week,
};
use crate::backtest::support::{Bench, fields, read_only};
use crate::candles::iv::IvForm;
use crate::candles::path::PathOrder;
use crate::candles::support::{candle_fixtures, copied, copy_into};
use crate::clock::unix_second;
use crate::results::entry_iv::read_entry_ivs;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const INFY_CHAIN: &str = "1MIN/CHAIN/NSE/INFY/2026";
const DAY_MS: u64 = 86_400_000;
const HEADER_TAG: [u8; 4] = [0; 4];

fn at(day: Date, clock: Time) -> i64 {
    (unix_second(day, clock) * 1_000) as i64
}

fn overnight(mut json: Value, entry: &str, exit: &str) -> Value {
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": exit });
    json["timing"] = json!({
        "entry": { "at": entry }, "exit_time": null, "no_reentry_after": null
    });
    json["overall_risk"] = Value::Null;
    json
}

fn opened(folder: &Path) -> Vec<i64> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    let opens = fills.iter().filter(|fill| fill.opens && fill.leg == 0);
    opens.map(|fill| fill.decision_ts).collect()
}

fn rated() -> OhlcBench {
    let mut bench = OhlcBench::new();
    bench.rates = vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 55_000_000,
    }];
    bench
}

#[test]
fn a_candle_day_s_second_cycle_prices_its_entry_at_the_close_as_a_first_day_does() {
    let bench = rated();
    let root = run_week();
    let mut run = candles(&root, PathOrder::Adverse);
    run.iv = Some(IvForm::Black76Frames);
    let mut json = overnight(put_credit(), "15:00:00", "09:20:00");
    json["legs"].as_array_mut().unwrap().truncate(1);
    let document = read_only(&json);
    let entry_ivs = |from: Date, to: Date| {
        let (folder, result) = bench.run(&document, ohlc_fields(from, to), &run);
        result.unwrap();
        let kept = read_entry_ivs(folder.path()).unwrap();
        let read: Vec<(i64, Option<f64>)> = kept.iter().map(|row| (row.ts, row.atm_iv)).collect();
        (opened(folder.path()), read)
    };
    let days = [MONDAY, MONDAY.next_day().unwrap(), WEDNESDAY];
    let (entries, kept) = entry_ivs(MONDAY, WEDNESDAY);
    assert_eq!(entries, days.map(|day| at(day, time!(15:00))));
    let alone: Vec<(i64, Option<f64>)> = days
        .iter()
        .flat_map(|day| entry_ivs(*day, *day).1)
        .collect();
    assert!(alone.iter().all(|(_, iv)| iv.is_some()), "{alone:?}");
    assert_eq!(kept, alone);
}

#[test]
fn a_positional_strategy_s_second_cycle_on_candles_runs_to_its_end() {
    let bench = rated();
    let root = copied(&run_week());
    copy_into(&candle_fixtures().join("RUN_CAS"), root.path());
    let run = candles(root.path(), PathOrder::Adverse);
    let mut json = overnight(put_credit(), "09:20:00", "09:30:00");
    json["strategy_type"] =
        json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "09:30:00" });
    let (august, last) = (date!(2026 - 08 - 10), date!(2026 - 08 - 11));
    let (folder, result) = bench.run(&read_only(&json), ohlc_fields(MONDAY, last), &run);
    result.unwrap();
    let entries = [MONDAY, august].map(|day| at(day, time!(09:20)));
    assert_eq!(opened(folder.path()), entries);
}

fn next_day_s_chain(root: &Path, next: Date) {
    let folder = root.join(INFY_CHAIN);
    let held = std::fs::File::open(folder.join(format!("{DAY}.bin.zst"))).unwrap();
    let raw = zstd::decode_all(held).unwrap();
    let mut rest = &raw[..];
    let mut moved = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let (record, after) = after.split_at(u32::from_le_bytes(*length) as usize);
        let mut record = record.to_vec();
        if record[..4] == HEADER_TAG {
            let (from, to) = (DAY.to_string(), next.to_string());
            let found = record
                .windows(from.len())
                .position(|w| w == from.as_bytes());
            let place = found.unwrap();
            record[place..place + to.len()].copy_from_slice(to.as_bytes());
        } else {
            let stamp = u64::from_le_bytes(record[4..12].try_into().unwrap());
            record[4..12].copy_from_slice(&(stamp + DAY_MS).to_le_bytes());
        }
        moved.extend(length);
        moved.extend(record);
        rest = after;
    }
    let packed = zstd::encode_all(&moved[..], 3).unwrap();
    std::fs::write(folder.join(format!("{next}.bin.zst")), packed).unwrap();
}

#[test]
fn a_stock_option_s_second_cycle_decides_at_the_closes_its_first_day_waited_for() {
    let next = DAY.next_day().unwrap();
    let root = copied(&sids());
    next_day_s_chain(root.path(), next);
    let sold = on_a_stock("INFY", json!([option("pe", "PE", "sell")]));
    let mut json = overnight(sold, "09:16:10", "09:15:30");
    json["timing"]["decide_on_bars"] = json!("1m");
    let days = (ohlc_fields(DAY, next), SLIPPAGE);
    let (folder, result) = run_document_in(root.path(), &stock_bench(), ("INFY", json), days);
    result.unwrap();
    let entries = [DAY, next].map(|day| at(day, time!(09:17)));
    assert_eq!(opened(folder.path()), entries);
}

#[test]
fn a_per_second_second_cycle_still_waits_for_its_bar_s_close() {
    const FIRST: Date = date!(2026 - 10 - 23);
    const NEXT: Date = date!(2026 - 10 - 26);
    let clocks = [
        time!(09:15),
        time!(09:16),
        time!(09:16:01),
        time!(09:20:30),
        time!(09:20:31),
        time!(09:21),
        time!(09:21:01),
    ];
    let traded = |volume: i64| -> Vec<(i64, Cell, Cell)> {
        let quoted = Cell {
            ltp: 10_000,
            oi: 4_000,
            volume,
            bid: 9_990,
            ask: 10_010,
        };
        let strikes = (-5..=5).map(|k| 2_500_000 + k * 5_000);
        strikes.map(|strike| (strike, quoted, quoted)).collect()
    };
    let root = tempfile::tempdir().unwrap();
    for day in [FIRST, NEXT] {
        let frames: Vec<Vec<u8>> = (900..)
            .zip(clocks)
            .map(|(volume, clock)| {
                let stamp = unix_second(day, clock) * 1_000;
                cell_frame(stamp, 2_500_000, &traded(volume))
            })
            .collect();
        let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
        let date = day.to_string();
        write_day_file(root.path(), "NIFTY", &date, "2026-10-27", &records);
    }
    let mut json = overnight(put_credit(), "09:20:30", "09:16:00");
    json["timing"]["decide_on_bars"] = json!("1m");
    let (folder, result) = Bench::written(root).run(&read_only(&json), fields(FIRST, NEXT));
    result.unwrap();
    let entries = [FIRST, NEXT].map(|day| at(day, time!(09:21)));
    assert_eq!(opened(folder.path()), entries);
}
