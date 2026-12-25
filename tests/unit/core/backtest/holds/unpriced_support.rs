use super::support::document;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::day::{DayOutcome, DayRun, DaySetup, Start};
use crate::backtest::days::Simulated;
use crate::backtest::input::AdminRows;
use crate::backtest::left_out::{LeftOutCycle, left_out_cycles, left_out_trades};
use crate::backtest::support::{Bench, fields};
use crate::backtest::vix::VixDay;
use crate::calendar::market::Unannualised;
use crate::clock::unix_second;
use crate::costs::brokerage::Plan;
use crate::costs::freeze::Freezes;
use crate::costs::support::plans;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::trades::Trade;
use crate::sim::cycle::Cycle;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::series::{column_of, columns};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use time::macros::{date, time};
use time::{Date, Time};

pub const DAYS: [Date; 5] = [
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 02),
    date!(2026 - 11 - 03),
];
pub const WEEK: [Date; 6] = [
    date!(2026 - 10 - 26),
    date!(2026 - 10 - 27),
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 02),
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
    pub quoted: bool,
    pub volume: i64,
    pub vix: i64,
}

pub const QUIET: Priced = Priced {
    spot: SPOT,
    call: Some(LTP),
    put: Some(LTP),
    quoted: true,
    volume: 900,
    vix: 1_234,
};
const VIX_BYTES: std::ops::Range<usize> = 28..36;

fn cell(ltp: i64, quoted: bool, volume: i64) -> Cell {
    let touch = |price: i64| if quoted { price } else { 0 };
    Cell {
        ltp,
        oi: 4_000,
        volume,
        bid: touch(ltp - 10),
        ask: touch(ltp + 10),
    }
}

pub fn bench_of(days: &[Date], priced: impl Fn(Date, Time) -> Priced) -> Bench {
    let root = tempfile::tempdir().unwrap();
    for day in days {
        let frames: Vec<Vec<u8>> = CLOCKS
            .iter()
            .map(|clock| {
                let Priced {
                    spot,
                    call,
                    put,
                    quoted,
                    volume,
                    vix,
                } = priced(*day, *clock);
                let other = cell(LTP, true, QUIET.volume);
                let rows: Vec<(i64, Cell, Cell)> = [
                    Some((CALL - 5_000, other, other)),
                    call.map(|ltp| (CALL, cell(ltp, quoted, volume), other)),
                    put.map(|ltp| (PUT, other, cell(ltp, quoted, volume))),
                    Some((PUT + 5_000, other, other)),
                ]
                .into_iter()
                .flatten()
                .collect();
                let mut frame = cell_frame(unix_second(*day, *clock) * 1_000, spot, &rows);
                frame[VIX_BYTES].copy_from_slice(&vix.to_le_bytes());
                frame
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

pub fn left_out(out: &Simulated, document: &Document) -> Vec<LeftOutCycle> {
    let cycles = out.left_out_cycles.iter();
    let cycles: Vec<Cycle> = cycles.map(|held| held.cycle.clone()).collect();
    left_out_cycles(&cycles, &out.trades, document)
}

pub fn kept_trades<'t>(out: &'t Simulated, document: &Document) -> Vec<&'t Trade> {
    let gone = left_out_trades(&left_out(out, document));
    let trades = out.trades.iter();
    trades
        .filter(|trade| !gone.contains(&trade.trade_id))
        .collect()
}

pub fn agreed_total(out: &Simulated, document: &Document) -> i64 {
    let days = out.days.iter().filter(|day| !day.status.is_gap());
    let daily: i64 = days.map(|day| day.gross_pnl.unwrap()).sum();
    let trades = kept_trades(out, document).into_iter();
    let traded: i64 = trades.map(|trade| trade.gross_pnl.unwrap()).sum();
    let drawn = out.equity.last().map_or(0, |point| point.equity);
    let walked = out.path.last().map_or(0, |stretch| stretch.last);
    assert_eq!([traded, drawn, walked], [daily; 3]);
    daily
}

pub fn unpriced(out: &Simulated) -> Vec<&Trade> {
    let trades = out.trades.iter();
    trades.filter(|trade| trade.exit_price.is_none()).collect()
}

pub fn replayed(bench: &Bench, document: &Document, date: Date) -> DayOutcome {
    let wanted: Vec<_> = columns(document).into_iter().map(column_of).collect();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = Arc::new(DayColumns::open(&bench.archive, nifty, date, &wanted).unwrap());
    let state = Expressions::of(document).unwrap().map(Mutex::new);
    let setup = DaySetup {
        document,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &[],
            ticks: &[],
        },
        brokerage: Some(Plan {
            name: "flat 20",
            rows: plans(),
            freezes: Freezes::NONE,
        }),
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: state.as_ref().map(|state| ExpressionDay {
            state,
            sessions_per_year: Err(Unannualised::NoSessions),
        }),
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
        pricing: None,
        ticks: None,
    };
    let vix = VixDay::of(Some(Arc::clone(&day)));
    let dates = Arc::new(DAYS.into_iter().collect());
    let run = DayRun::open_with_days(&setup, day, vix, Start::DAY, dates).unwrap();
    run.finish(&AtomicBool::new(false)).unwrap()
}
