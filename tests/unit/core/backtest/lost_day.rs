use crate::adjust::curve::view_curve;
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::{Bench, edited, fields};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::equity::{EQUITY_FILE, EquityPoint};
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::{VIEW_DIR, ViewDay, ViewTrade};
use crate::spec::document::Document;
use serde_json::Value;
use std::path::Path;
use time::Date;
use time::macros::date;

const LOST: Date = date!(2026 - 10 - 26);
const KNOWN: Date = date!(2026 - 10 - 28);
const KNOWN_GROSS: i64 = -695_500;

fn exits_after_the_data_ends() -> Document {
    edited(|json| {
        json["session"]["end"] = Value::from("15:40:00");
        json["timing"]["exit_time"] = Value::from("15:39:00");
    })
}

fn ran(from: Date, to: Date) -> (Bench, tempfile::TempDir) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&exits_after_the_data_ends(), fields(from, to));
    summary.unwrap();
    (bench, folder)
}

fn view(folder: &Path) -> std::path::PathBuf {
    folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR)
}

#[test]
fn a_run_keeps_no_seconds_of_a_lost_day_and_the_later_days_as_if_it_were_not_there() {
    let (_both, across) = ran(LOST, KNOWN);
    let (_one, alone) = ran(KNOWN, KNOWN);
    let days: Vec<DailyRow> = read_table(&across.path().join(DAILY_FILE)).unwrap();
    let gross: Vec<Option<i64>> = days.iter().map(|day| day.gross_pnl).collect();
    assert_eq!(gross, [None, Some(KNOWN_GROSS)]);
    let points: Vec<EquityPoint> = read_table(&across.path().join(EQUITY_FILE)).unwrap();
    assert!(!points.is_empty());
    assert!(points.iter().all(|point| point.date == KNOWN));
    let expected: Vec<EquityPoint> = read_table(&alone.path().join(EQUITY_FILE)).unwrap();
    assert_eq!(points, expected);
    let path: Vec<Stretch> = read_table(&across.path().join(PATH_FILE)).unwrap();
    let expected: Vec<Stretch> = read_table(&alone.path().join(PATH_FILE)).unwrap();
    assert!(!path.is_empty());
    assert_eq!(path, expected);
}

#[test]
fn the_base_view_names_the_lost_day_and_draws_the_rest() {
    let (_bench, across) = ran(LOST, KNOWN);
    let days: Vec<ViewDay> = read_table(&view(across.path()).join(DAILY_FILE)).unwrap();
    assert_eq!(days[0].day.status, DayStatus::NoData);
    assert!(!days[0].kept && days[1].kept);
    let stored: Vec<Trade> = read_table(&across.path().join(TRADES_FILE)).unwrap();
    assert!(stored.iter().any(|trade| trade.entry_date == LOST));
    let trades: Vec<ViewTrade> = read_table(&view(across.path()).join(TRADES_FILE)).unwrap();
    assert!(trades.iter().all(|trade| trade.trade.entry_date == KNOWN));
    let points: Vec<EquityPoint> = read_table(&across.path().join(EQUITY_FILE)).unwrap();
    let curve = view_curve(&points, &days, &[]);
    assert!(curve.iter().all(|point| point.point.date == KNOWN));
    assert_eq!(curve.last().unwrap().equity, days[1].day.net_pnl);
    assert!(days[1].day.net_pnl.is_some());
}
