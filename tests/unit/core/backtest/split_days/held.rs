use super::files::Scaled;
use super::support::*;
use crate::backtest::candle_trials::run_trials_on_candles;
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_stock_support::{equity, stock_catalogue_of};
use crate::backtest::ohlc_support::{candles, ohlc_fields};
use crate::backtest::support::{read_only, strategy};
use crate::backtest::trials::Trial;
use crate::candles::path::PathOrder;
use crate::clock::ist_date;
use crate::results::daily::DailyRow;
use crate::results::trades::Trade;
use crate::spec::values::ParamValues;
use crate::splits::{SplitEvent, StockSplit};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const HELD: &str = "held across its 20-for-1 split of 2026-12-23";
const SAID: &str = "left out: held across a split or bonus";
const RANGE: (Date, Date) = (BOSCHLTD[0], BOSCHLTD[5]);

fn moving() -> Stock {
    let days: Vec<Scaled> = BOSCHLTD
        .iter()
        .zip(0i64..)
        .map(|(date, place)| Scaled {
            date: *date,
            cash: place * 100
                + match *date >= BOSCHLTD[3] {
                    true => 280_000,
                    false => 5_605_000,
                },
            future: None,
            chain: None,
        })
        .collect();
    Stock::new("BOSCHLTD", 500, &days)
}

fn dates(events: &[(Date, Value)]) -> Vec<Date> {
    events.iter().map(|event| event.0).collect()
}

#[test]
fn a_share_held_over_the_step_is_left_out_whole_and_one_opened_after_it_is_kept_over_the_split() {
    let stock = moving();
    let mut document = overnight("BOSCHLTD", json!([equity()]));
    document["filters"]["excluded_dates"] = json!([BOSCHLTD[5].to_string()]);
    let gross = |trade: &Trade| trade.gross_pnl.unwrap();
    let silent = stock.ran(&document, RANGE, &[]).trades();
    let fall = silent.iter().map(gross).min().unwrap();
    assert!(fall < -5_000_000, "the step is booked as a move: {fall}");
    let ran = stock.ran(&document, RANGE, &[twentyfold(true)]);
    let cycles = ran.record.left_out_cycles.clone().unwrap();
    let left: Vec<(Date, Option<&str>)> = cycles
        .iter()
        .map(|cycle| (cycle.entered, cycle.reason.as_deref()))
        .collect();
    assert_eq!(left, [(BOSCHLTD[2], Some(HELD))]);
    let mut kept = ran.trades();
    kept.retain(|trade| !cycles[0].trades.contains(&trade.trade_id));
    assert!(kept.iter().all(|trade| gross(trade).abs() < 1_000));
    let over_the_split = |trade: &&Trade| trade.entry_date == BOSCHLTD[3];
    let over = kept.iter().find(over_the_split).unwrap();
    let left = over.exit_ts.and_then(|ts| ist_date((ts / 1_000) as u64));
    assert_eq!(left, Some(BOSCHLTD[4]));
    let days = ran.days();
    let known = days.iter().filter(|day| !day.status.is_gap());
    let daily: i64 = known.map(|day| day.gross_pnl.unwrap()).sum();
    assert_eq!(daily, kept.iter().map(gross).sum::<i64>());
    assert_eq!(ran.equity().last().unwrap().equity, daily);
    let said = format!("1 position {SAID}");
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
    let told = ran.events("cycle_left_out");
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1["reason"], HELD);
    assert_eq!(dates(&ran.events("held_across_split")), [BOSCHLTD[3]]);
}

#[test]
fn the_days_after_a_split_with_no_step_equal_those_of_a_run_that_starts_there() {
    let stock = super::techm();
    let document = overnight("TECHM", json!([equity()]));
    let rows = [bonus(true)];
    let ran = stock.ran(&document, (TECHM[1], TECHM[5]), &rows);
    let cycles = ran.record.left_out_cycles.clone().unwrap();
    let entered: Vec<Date> = cycles.iter().map(|cycle| cycle.entered).collect();
    assert_eq!(entered, [TECHM[3]]);
    let after = stock.ran(&document, (TECHM[4], TECHM[5]), &rows);
    let mut days: Vec<DailyRow> = ran.days();
    days.retain(|day| day.date >= TECHM[4]);
    assert_eq!(days, after.days());
}

fn techm_at(cash: [i64; 6]) -> Stock {
    let days: Vec<Scaled> = TECHM
        .iter()
        .zip(cash)
        .map(|(date, cash)| Scaled {
            date: *date,
            cash,
            future: None,
            chain: None,
        })
        .collect();
    Stock::new("TECHM", 600, &days)
}

fn small_bonus(first_day: Date) -> StockSplit {
    StockSplit {
        first_day,
        new_shares: 11,
        old_shares: 10,
        ..bonus(true)
    }
}

#[test]
fn a_real_gap_long_before_a_small_bonus_keeps_its_position() {
    let stock = techm_at([90_000, 90_000, 90_000, 84_600, 84_600, 84_600]);
    let document = overnight("TECHM", json!([equity()]));
    let range = (TECHM[0], TECHM[5]);
    let plain = stock.ran(&document, range, &[]);
    let ran = stock.ran(&document, range, &[small_bonus(date!(2027 - 06 - 01))]);
    assert_eq!(ran.trades(), plain.trades());
    assert_eq!(ran.days(), plain.days());
    assert!(ran.record.left_out_cycles.is_none());
    let ran = stock.ran(&document, range, &[small_bonus(TECHM[5])]);
    let cycles = ran.record.left_out_cycles.unwrap();
    assert_eq!(cycles[0].entered, TECHM[2]);
}

#[test]
fn an_ordinary_night_before_a_rights_issue_of_three_percent_is_not_its_step() {
    let stock = techm_at([90_000, 90_000, 90_000, 87_600, 87_600, 87_600]);
    let document = overnight("TECHM", json!([equity()]));
    let range = (TECHM[0], TECHM[5]);
    let rights = StockSplit {
        new_shares: 103,
        old_shares: 100,
        event: Some(SplitEvent::Rights),
        ..small_bonus(date!(2026 - 12 - 03))
    };
    let plain = stock.ran(&document, range, &[]);
    let ran = stock.ran(&document, range, &[rights]);
    assert_eq!(ran.trades(), plain.trades());
    assert!(ran.record.left_out_cycles.is_none());
    assert!(ran.events("split_crossed").is_empty());
}

#[test]
fn a_second_gap_in_the_window_of_one_split_drops_no_position() {
    let stock = techm_at([90_000, 84_600, 84_600, 79_500, 79_500, 79_500]);
    let document = overnight("TECHM", json!([equity()]));
    let split = small_bonus(date!(2026 - 12 - 03));
    let ran = stock.ran(&document, (TECHM[0], TECHM[5]), &[split]);
    let cycles = ran.record.left_out_cycles.clone().unwrap();
    let entered: Vec<Date> = cycles.iter().map(|cycle| cycle.entered).collect();
    assert_eq!(entered, [TECHM[0]]);
    assert_eq!(dates(&ran.events("split_crossed")), [TECHM[1]]);
}

fn entering(condition: &str) -> Value {
    let mut document = intraday("BOSCHLTD", json!([equity()]));
    document["timing"]["entry"] = json!({ "between": ["09:15:00", "14:00:00"] });
    document["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    document
}

#[test]
fn an_average_of_bars_starts_again_at_the_step_and_reads_no_price_of_the_old_scale() {
    let stock = moving();
    let document = entering("spot < sma(bar(spot, \"15m\").close, 20) - 1000");
    let silent = stock.ran(&document, RANGE, &[]);
    assert_eq!(silent.traded(), [BOSCHLTD[3]]);
    let ran = stock.ran(&document, RANGE, &[twentyfold(true)]);
    assert!(ran.fills().is_empty());
    assert_eq!(dates(&ran.events("split_crossed")), [BOSCHLTD[3]]);
}

pub(super) fn trial_of(stock: &Stock, json: &Value, rows: &[StockSplit]) -> (TempDir, Vec<String>) {
    let days = match stock.symbol {
        "TECHM" => TECHM,
        _ => BOSCHLTD,
    };
    trial_over(stock, json, rows, (days[1], days[5]))
}

pub(super) fn trial_over(
    stock: &Stock,
    json: &Value,
    rows: &[StockSplit],
    (from, to): (Date, Date),
) -> (TempDir, Vec<String>) {
    let fields = ohlc_fields(from, to);
    let root = stock.root.path();
    let catalogue = stock_catalogue_of(stock.symbol, &stock.bench, root, &fields).with_splits(rows);
    let (document, folder) = (read_only(json), tempfile::tempdir().unwrap());
    let input = RunInput {
        document: &document,
        strategy: strategy(),
        fields,
        brokerage: None,
        archive: &stock.bench.archive,
        tables: AdminRows {
            sessions: &stock.bench.sessions,
            lot_sizes: &stock.bench.lot_sizes,
            charges: &stock.bench.charges,
            holidays: &[],
            ticks: &[],
        },
        catalogue: &catalogue,
        folder: folder.path(),
        store: None,
    };
    let values = ParamValues::new();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let mut labels = Vec::new();
    run_trials_on_candles(
        &input,
        &candles(root, PathOrder::Adverse),
        &Extras {
            risk_free_rates: &stock.bench.rates,
            ..Extras::default()
        },
        &trials,
        1,
        (&mut |_| {}, &mut |_, summary| {
            labels = summary.metrics.labels.clone()
        }),
        &AtomicBool::new(false),
    )
    .unwrap();
    (folder, labels)
}

#[test]
fn a_sweep_s_trial_leaves_out_what_its_own_run_leaves_out() {
    let stock = moving();
    let rows = [twentyfold(true)];
    let json = overnight("BOSCHLTD", json!([equity()]));
    let own = stock.ran(&json, (BOSCHLTD[1], BOSCHLTD[5]), &rows);
    let (folder, labels) = trial_of(&stock, &json, &rows);
    assert_eq!(labels, own.labels);
    for file in ["trades.parquet", "daily.parquet", "run.json"] {
        let bytes = |folder: &Path| std::fs::read(folder.join(file)).unwrap();
        assert_eq!(bytes(folder.path()), bytes(own.folder.path()), "{file}");
    }
}
