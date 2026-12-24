use super::unpriced_support::*;
use crate::adjust::curve::view_curve;
use crate::adjust::view::{Adjusted, Run, Stored, adjust};
use crate::backtest::record::RUN_FILE;
use crate::backtest::support::fields;
use crate::metrics::unknowns::{Sources, causes};
use crate::metrics::value::Value as Figure;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::equity::{EQUITY_FILE, EquityPoint};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::settings::Settings;
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::{ViewDay, ViewTrade};
use serde_json::Value;
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::time;

const RISEN: i64 = 12_000;
const TICK: i64 = 5;

struct Files {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
    path: Vec<Stretch>,
    events: Vec<Event>,
}

fn stored_run(from: Date, to: Date) -> TempDir {
    let bench = bench_of(&DAYS[..4], |day, clock| Priced {
        call: match (day == DAYS[1], day == DAYS[3] && clock >= time!(09:30)) {
            (true, _) => None,
            (_, true) => Some(RISEN),
            _ => Some(LTP),
        },
        ..QUIET
    });
    let document = overnight("09:20:00", "09:16:00", |_| {});
    let (folder, summary) = bench.run(&document, fields(from, to));
    summary.unwrap();
    folder
}

fn read(folder: &Path) -> Files {
    Files {
        fills: read_table(&folder.join(FILLS_FILE)).unwrap(),
        trades: read_table(&folder.join(TRADES_FILE)).unwrap(),
        days: read_table(&folder.join(DAILY_FILE)).unwrap(),
        path: read_table(&folder.join(PATH_FILE)).unwrap(),
        events: read_table(&folder.join(EVENTS_FILE)).unwrap(),
    }
}

fn adjusted(files: &Files, settings: &Settings) -> Adjusted {
    let stored = Stored {
        fills: &files.fills,
        trades: &files.trades,
        days: &files.days,
        path: &files.path,
    };
    let run = Run {
        intraday: false,
        ..crate::adjust::support::run(true)
    };
    adjust(&stored, settings, &run)
}

fn whole(figure: &Option<Figure>) -> i64 {
    match figure {
        Some(Figure::Whole(paise)) => *paise,
        other => panic!("{other:?} is no whole figure"),
    }
}

#[test]
fn the_base_view_leaves_the_lost_day_out_of_every_figure_and_keeps_the_rest() {
    let folder = stored_run(DAYS[0], DAYS[3]);
    let view = folder.path().join("analysis/base/view");
    let days: Vec<ViewDay> = read_table(&view.join(DAILY_FILE)).unwrap();
    let statuses: Vec<(DayStatus, bool)> =
        days.iter().map(|day| (day.day.status, day.kept)).collect();
    assert_eq!(
        statuses,
        [
            (DayStatus::Traded, true),
            (DayStatus::NoData, false),
            (DayStatus::Traded, true),
            (DayStatus::Traded, true),
        ]
    );
    assert!(days[1].day.is_lost() && days[1].removed_by.is_none());
    let trades: Vec<ViewTrade> = read_table(&view.join(TRADES_FILE)).unwrap();
    let entered: Vec<Date> = trades
        .iter()
        .map(|viewed| viewed.trade.entry_date)
        .collect();
    assert_eq!(entered, [DAYS[2], DAYS[3]]);
    let stored: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    assert_eq!(stored.len(), 3);
}

#[test]
fn every_figure_of_a_run_with_a_lost_day_is_known_and_counts_the_kept_days() {
    let files = read(stored_run(DAYS[0], DAYS[3]).path());
    let found = adjusted(&files, &Settings::default());
    let kept = |of: fn(&DailyRow) -> Option<i64>| -> i64 {
        let days = found.days.iter().filter(|day| day.kept);
        days.map(|day| of(&day.day).unwrap()).sum()
    };
    let metrics = &found.metrics;
    assert_eq!(whole(&metrics.net_pnl.value), kept(|day| day.net_pnl));
    assert_eq!(whole(&metrics.gross_pnl.value), kept(|day| day.gross_pnl));
    assert_eq!(whole(&metrics.charges.value), kept(|day| day.charges));
    assert_eq!(whole(&metrics.days_total.value), 3);
    assert_eq!(whole(&metrics.trades.value), 2);
    for known in [
        &metrics.win_rate,
        &metrics.max_drawdown,
        &metrics.intraday_max_drawdown,
        &metrics.largest_loss_trade,
        &metrics.slippage_measured,
    ] {
        assert!(known.value.is_some(), "{known:?}");
    }
    assert_eq!((found.record.kept_days, found.record.gap_days), (3, 1));
    let sources = Sources {
        days: &found.days,
        trades: &found.trades,
        fills: &files.fills,
        events: &files.events,
    };
    assert_eq!(causes(&sources, None), []);
}

#[test]
fn a_slippage_percentage_on_such_a_run_is_known_and_costs_the_kept_days_fills() {
    let files = read(stored_run(DAYS[0], DAYS[3]).path());
    let settings = Settings {
        slippage_pct_ppb: Some(5_000_000),
        ..Settings::default()
    };
    let base = adjusted(&files, &Settings::default());
    let found = adjusted(&files, &settings);
    let line = whole(&found.metrics.slippage_pct.value);
    let fills = files.fills.iter().filter(|fill| fill.date != DAYS[1]);
    let premium: i64 = fills.map(|fill| fill.fill_price * fill.quantity).sum();
    let exact = premium / 200;
    assert!((exact..=exact + files.fills.len() as i64 * TICK * LOT).contains(&line));
    assert!(whole(&found.metrics.net_pnl.value) < whole(&base.metrics.net_pnl.value) - exact / 2);
    assert_eq!(found.days[1].pct_slippage, None);
    assert_eq!(found.trades.len(), 2);
}

#[test]
fn the_view_s_days_after_the_lost_one_equal_those_of_a_run_that_starts_there() {
    let whole = read(stored_run(DAYS[0], DAYS[3]).path());
    let after = read(stored_run(DAYS[2], DAYS[3]).path());
    let of = |files: &Files| adjusted(files, &Settings::default());
    assert_eq!(of(&whole).days[2..], of(&after).days[..]);
    let nets = |view: &Adjusted| -> Vec<Option<i128>> {
        view.trades
            .iter()
            .map(|viewed| viewed.trade.net_pnl)
            .collect()
    };
    assert_eq!(nets(&of(&whole)), nets(&of(&after)));
}

#[test]
fn the_view_s_curve_runs_on_from_the_last_known_day_past_the_lost_one() {
    let curve = |folder: &Path| -> Vec<(i64, i64)> {
        let files = read(folder);
        let points: Vec<EquityPoint> = read_table(&folder.join(EQUITY_FILE)).unwrap();
        let view = adjusted(&files, &Settings::default());
        view_curve(&points, &view.days, &[])
            .iter()
            .filter(|drawn| drawn.point.date > DAYS[1])
            .map(|drawn| (drawn.point.ts, drawn.equity.unwrap()))
            .collect()
    };
    let folder = stored_run(DAYS[0], DAYS[3]);
    let first = adjusted(&read(folder.path()), &Settings::default());
    let first = first.days[0].day.net_pnl.unwrap();
    let alone = curve(stored_run(DAYS[2], DAYS[3]).path());
    let shifted: Vec<(i64, i64)> = alone.iter().map(|(ts, at)| (*ts, at + first)).collect();
    assert!(shifted.len() > 10);
    assert_eq!(curve(folder.path()), shifted);
}

#[test]
fn the_run_s_record_gains_no_key_and_the_earlier_release_s_rows_read_as_they_did() {
    let folder = stored_run(DAYS[0], DAYS[3]);
    let text = std::fs::read_to_string(folder.path().join(RUN_FILE)).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    let keys: Vec<&String> = record.as_object().unwrap().keys().collect();
    assert!(keys.iter().all(|key| !key.contains("lost")), "{keys:?}");
    assert_eq!(record["days_traded"], 3);
    let mut files = read(folder.path());
    for day in &mut files.days[1..] {
        day.status = DayStatus::Traded;
        (day.gross_pnl, day.net_pnl) = (None, None);
    }
    let found = adjusted(&files, &Settings::default());
    assert!(found.days.iter().all(|day| day.kept));
    assert_eq!(found.metrics.net_pnl.value, None);
    assert_eq!(found.trades.len(), 3);
}
