use super::lost_dates;
use crate::adjust::support::{SECOND_0, daily, gap, numbered, run, simulated};
use crate::adjust::view::{Adjusted, Run, Stored, adjust};
use crate::costs::support::tables;
use crate::exchange::Exchange;
use crate::metrics::value::Value;
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::fills::{Fill, FillReason, Side};
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::sim::book::Sim;
use crate::sim::day::Day;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::support::{Script, ce, order};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const FIRST: Date = date!(2026 - 10 - 29);
const SECOND: Date = date!(2026 - 10 - 30);
const A_DAY: u64 = 86_400;

fn lost(date: Date, open: u64, first_fill: u32, first_trade: u32) -> Day {
    let mut script = Script::default();
    script.quote(ce(), open, 10_170, 10_150, 10_190);
    script.quote(ce(), open + 1, 10_160, 10_140, 10_180);
    let context = Context {
        date,
        exchange: Exchange::Nse,
        close_second: open + 1_000,
        tables: tables(true),
        model: Model::NEXT_TOUCH,
    };
    let mut sim = Sim::new(context, "NIFTY", first_fill, first_trade);
    script.at_now(open);
    sim.decide(&script, open, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    script.at_now(open + 1);
    sim.fill_pending(&script, open + 1);
    script.at_now(open + 10);
    sim.exit(&script, open + 10, 0, FillReason::TimeExit)
        .unwrap();
    sim.close_day()
}

struct Held {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
}

fn two_days() -> Held {
    let known = simulated(FIRST, SECOND_0, 12_710);
    let gone = lost(SECOND, SECOND_0 + A_DAY, 3, 2);
    let days = vec![
        daily(FIRST, &known, Some(5), Some(1_500), Some(1_500)),
        daily(SECOND, &gone, Some(4), Some(1_100), Some(1_100)),
    ];
    Held {
        fills: known.fills.into_iter().chain(gone.fills).collect(),
        trades: known.trades.into_iter().chain(gone.trades).collect(),
        days,
    }
}

fn viewed(held: &Held, settings: &Settings, intraday: bool) -> Adjusted {
    let stored = Stored {
        fills: &held.fills,
        trades: &held.trades,
        days: &held.days,
        path: &[],
    };
    let run = Run {
        intraday,
        ..run(true)
    };
    adjust(&stored, settings, &run)
}

fn view(held: &Held, settings: &Settings) -> Adjusted {
    viewed(held, settings, true)
}

#[test]
fn a_day_whose_exit_was_lost_leaves_every_figure_and_the_others_stay_known() {
    let held = two_days();
    assert_eq!(held.days[1].status, DayStatus::Traded);
    assert_eq!(held.days[1].gross_pnl, None);
    let found = view(&held, &Settings::default());
    let day = &found.days[1];
    assert_eq!(day.day.status, DayStatus::NoData);
    assert!(!day.kept && day.removed_by.is_none());
    let amounts = [
        day.day.gross_pnl,
        day.day.spread_slippage,
        day.day.charges,
        day.day.net_pnl,
        day.pct_slippage,
    ];
    assert_eq!(amounts, [None; 5]);
    assert_eq!((day.day.trades, day.day.max_open_loss), (0, 0));
    assert_eq!((day.day.max_profit_ts, day.day.max_loss_ts), (None, None));
    assert_eq!(day.day.first_entry_ts, held.days[1].first_entry_ts);
    assert!(day.day.first_entry_ts.is_some());
    assert_eq!(found.trades.len(), 1);
    assert_eq!((found.record.kept_days, found.record.gap_days), (1, 1));
    let net = found.days[0].day.net_pnl.unwrap();
    assert_eq!(found.metrics.net_pnl.value, Some(Value::Whole(net)));
    assert_eq!(found.metrics.days_total.value, Some(Value::Whole(1)));
}

#[test]
fn it_reads_as_the_run_would_without_that_day() {
    let held = two_days();
    let whole = view(&held, &Settings::default());
    let known = simulated(FIRST, SECOND_0, 12_710);
    let alone = Held {
        days: vec![held.days[0].clone(), gap(SECOND)],
        fills: known.fills,
        trades: known.trades,
    };
    let alone = view(&alone, &Settings::default());
    assert_eq!(whole.metrics, alone.metrics);
    assert_eq!(whole.trades, alone.trades);
}

#[test]
fn a_filter_that_removes_the_day_still_does() {
    let held = two_days();
    let settings = Settings {
        dte: Some(vec![5]),
        ..Settings::default()
    };
    let found = view(&held, &settings);
    assert_eq!(found.days[1].day.status, DayStatus::Filtered);
    assert_eq!(found.days[1].removed_by.as_deref(), Some("dte"));
    assert_eq!(found.days[1].day.net_pnl, Some(0));
    assert_eq!((found.record.kept_days, found.record.gap_days), (1, 0));
}

#[test]
fn a_position_a_strategy_carries_may_stay_open_so_its_day_is_not_lost() {
    let found = viewed(&two_days(), &Settings::default(), false);
    let day = &found.days[1];
    assert!(day.kept);
    assert_eq!(
        (day.day.status, day.day.gross_pnl),
        (DayStatus::Traded, None)
    );
    assert_eq!(found.metrics.net_pnl.value, None);
    assert_eq!(found.trades.len(), 2);
}

#[test]
fn only_a_trade_with_no_exit_price_loses_its_day() {
    let held = two_days();
    assert_eq!(lost_dates(&held.trades, true), BTreeSet::from([SECOND]));
    assert_eq!(lost_dates(&held.trades, false), BTreeSet::new());
    let exited: Vec<Trade> = held
        .trades
        .iter()
        .map(|trade| Trade {
            exit_price: Some(trade.entry_price),
            ..trade.clone()
        })
        .collect();
    assert_eq!(lost_dates(&exited, true), BTreeSet::new());
}

#[test]
fn an_unknown_settlement_is_its_own_unknown_and_loses_no_day() {
    let settled: Vec<Trade> = two_days()
        .trades
        .iter()
        .map(|trade| Trade {
            exit_reason: FillReason::Expiry,
            ..trade.clone()
        })
        .collect();
    assert!(settled.iter().any(|trade| trade.exit_price.is_none()));
    assert_eq!(lost_dates(&settled, true), BTreeSet::new());
}

#[test]
fn an_exit_valued_at_a_later_price_keeps_its_day() {
    let known = numbered(SECOND, SECOND_0 + A_DAY, 12_710, 3, 2);
    assert_eq!(lost_dates(&known.trades, true), BTreeSet::new());
}
