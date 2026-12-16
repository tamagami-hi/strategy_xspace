use super::support::*;
use crate::archive::support::fixtures;
use crate::backtest::support::read_only;
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::results::daily::DayStatus;
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use crate::spec::validate::semantics;
use crate::sweep::declared::declared;
use crate::sweep::grid::grid;
use crate::tables::{Segment, SessionRow};
use serde_json::{Value, json};
use std::fs;
use time::macros::{date, time};
use time::{Date, Time};

pub(super) const STOPPED: Date = date!(2026 - 10 - 30);
const LOT: i64 = 65;

pub(super) fn bench() -> Bench {
    let mut bench = Bench::new("example-b");
    bench.sessions = vec![SessionRow {
        id: 601,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2026 - 01 - 01),
        verified: true,
        on_date: None,
    }];
    bench
}

pub(super) fn example_b() -> Document {
    let path = fixtures().join("examples/example_b.json");
    read_only(&serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap())
}

fn ms(on: Date, at: Time) -> i64 {
    unix_second(on, at) as i64 * 1000
}

type Row = (i64, i64, u16, Side, i64, FillReason);

fn row(on: Date, decided: Time, filled: Time, side: Side, price: i64, reason: FillReason) -> Row {
    (ms(on, decided), ms(on, filled), 0, side, price, reason)
}

#[test]
fn example_b_reproduces_its_hand_written_fills_over_its_warm_up_days() {
    let bench = bench();
    let (folder, result) = bench.run(&example_b(), STOPPED);
    result.unwrap();
    let (fills, trades, days) = rows(&folder);
    let found: Vec<Row> = fills
        .iter()
        .map(|f| (f.decision_ts, f.ts, f.leg, f.side, f.fill_price, f.reason))
        .collect();
    assert_eq!(
        found,
        [
            row(
                FIRST,
                time!(10:35),
                time!(10:35:01),
                Side::Buy,
                2_506_100,
                FillReason::Entry
            ),
            row(
                FIRST,
                time!(12:10),
                time!(12:10:01),
                Side::Sell,
                2_500_540,
                FillReason::Signal
            ),
            row(
                FIRST,
                time!(13:05),
                time!(13:05:01),
                Side::Buy,
                2_508_180,
                FillReason::Entry
            ),
            row(
                FIRST,
                time!(15:15),
                time!(15:15:01),
                Side::Sell,
                2_508_600,
                FillReason::TimeExit
            ),
            row(
                STOPPED,
                time!(10:45),
                time!(10:45:01),
                Side::Buy,
                2_510_280,
                FillReason::Entry
            ),
            row(
                STOPPED,
                time!(11:07:30),
                time!(11:07:31),
                Side::Sell,
                2_502_230,
                FillReason::StopLoss
            ),
        ]
    );
    assert_eq!(trades.len(), 3);
    assert!(trades.iter().all(|trade| trade.quantity == LOT));
    let first_day = LOT * (2_500_540 - 2_506_100 + 2_508_600 - 2_508_180);
    let second_day = LOT * (2_502_230 - 2_510_280);
    assert_eq!(first_day, -334_100);
    assert_eq!(second_day, -523_250);
    let gross: Vec<Option<i64>> = days.iter().map(|day| day.gross_pnl).collect();
    assert_eq!(gross, [Some(first_day), Some(second_day)]);
    assert!(days.iter().all(|day| day.status == DayStatus::Traded));
}

#[test]
fn a_stop_three_atr_wide_survives_the_drop_two_atr_did_not() {
    let path = fixtures().join("examples/example_b.json");
    let mut json: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    json["parameters"]["atr_mult"]["value"] = json!(3);
    let bench = bench();
    let (folder, result) = bench.run(&read_only(&json), STOPPED);
    result.unwrap();
    let (fills, ..) = rows(&folder);
    assert_eq!(
        fills
            .iter()
            .filter(|fill| fill.reason == FillReason::StopLoss)
            .count(),
        0
    );
    assert_eq!(fills.last().unwrap().date, STOPPED);
}

#[test]
fn it_saves_with_its_two_warnings_and_sweeps_twelve_trials() {
    let document = example_b();
    let codes: Vec<&str> = semantics(&document).iter().map(|i| i.code).collect();
    assert_eq!(codes, ["W_FUTURES_FROM", "W_SLIPPAGE_UNSET"]);
    let swept = declared(&document.parameters, 100).unwrap();
    assert_eq!(grid(&swept, 100).unwrap().len(), 12);
}
