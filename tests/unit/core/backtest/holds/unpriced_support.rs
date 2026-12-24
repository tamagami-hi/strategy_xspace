use super::support::document;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::days::Simulated;
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::trades::Trade;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

pub const DAYS: [Date; 5] = [
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 02),
    date!(2026 - 11 - 03),
];
pub const SPOT: i64 = 2_500_000;
pub const CALL: i64 = 2_500_000;
pub const PUT: i64 = 2_505_000;
pub const LTP: i64 = 10_000;
pub const LOT: i64 = 65;
const EXPIRY: &str = "2026-11-03";
const NEXT_EXPIRY: &str = "2026-11-10";
const CLOCKS: [Time; 13] = [
    time!(09:15),
    time!(09:16),
    time!(09:16:01),
    time!(09:20),
    time!(09:20:01),
    time!(09:30),
    time!(09:30:01),
    time!(10:00),
    time!(10:00:01),
    time!(15:00),
    time!(15:00:01),
    time!(15:15),
    time!(15:15:01),
];

#[derive(Debug, Clone, Copy)]
pub struct Priced {
    pub spot: i64,
    pub call: Option<i64>,
    pub put: Option<i64>,
}

pub const QUIET: Priced = Priced {
    spot: SPOT,
    call: Some(LTP),
    put: Some(LTP),
};

fn cell(ltp: i64) -> Cell {
    Cell {
        ltp,
        oi: 4_000,
        volume: 900,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

pub fn bench_of(days: &[Date], priced: impl Fn(Date, Time) -> Priced) -> Bench {
    let root = tempfile::tempdir().unwrap();
    for day in days {
        let frames: Vec<Vec<u8>> = CLOCKS
            .iter()
            .map(|clock| {
                let Priced { spot, call, put } = priced(*day, *clock);
                let other = cell(LTP);
                let rows: Vec<(i64, Cell, Cell)> = [
                    Some((CALL - 5_000, other, other)),
                    call.map(|ltp| (CALL, cell(ltp), other)),
                    put.map(|ltp| (PUT, other, cell(ltp))),
                    Some((PUT + 5_000, other, other)),
                ]
                .into_iter()
                .flatten()
                .collect();
                cell_frame(unix_second(*day, *clock) * 1_000, spot, &rows)
            })
            .collect();
        let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
        let expiry = match *day <= DAYS[4] {
            true => EXPIRY,
            false => NEXT_EXPIRY,
        };
        write_day_file(root.path(), "NIFTY", &day.to_string(), expiry, &records);
    }
    Bench::written(root)
}

pub fn overall_stop(paise: i64) -> Value {
    json!({
        "stop_loss": { "type": "mtm", "value_paise": -paise },
        "check_on": { "type": "ltp" }
    })
}

pub fn overnight(entry: &str, exit: &str, change: impl FnOnce(&mut Value)) -> Document {
    document(json!({ "type": "btst", "exit_next_day_at": exit }), |doc| {
        doc["timing"]["entry"] = json!({ "at": entry });
        doc["overall_risk"] = overall_stop(100_000);
        change(doc);
    })
}

pub fn ran(bench: &Bench, document: &Document, from: Date, to: Date) -> Simulated {
    bench.simulate(document, fields(from, to), None)
}

pub fn seen_on(out: &Simulated, day: Date) -> Vec<(i64, i64, u16, i64, String)> {
    let shown = |fill: &Fill| {
        let reason = format!("{:?}", fill.reason);
        (fill.ts, fill.decision_ts, fill.leg, fill.fill_price, reason)
    };
    let on_day = out.fills.iter().filter(|fill| fill.date == day);
    on_day.map(shown).collect()
}

pub fn said(out: &Simulated, kind: &str) -> Vec<(Date, Value)> {
    let read = |event: &Event| (event.date, serde_json::from_str(&event.detail).unwrap());
    let of_kind = out.events.iter().filter(|event| event.kind == kind);
    of_kind.map(read).collect()
}

pub fn unpriced(out: &Simulated) -> Vec<&Trade> {
    let trades = out.trades.iter();
    trades.filter(|trade| trade.exit_price.is_none()).collect()
}
