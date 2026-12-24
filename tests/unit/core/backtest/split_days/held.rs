use super::files::Scaled;
use super::support::*;
use crate::backtest::candle_trials::run_trials_on_candles;
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_stock_support::{equity, stock_catalogue_of};
use crate::backtest::ohlc_support::{candles, ohlc_fields};
use crate::backtest::support::{read_only, strategy};
use crate::backtest::trials::Trial;
use crate::candles::path::PathOrder;
use crate::results::daily::DailyRow;
use crate::results::trades::Trade;
use crate::spec::values::ParamValues;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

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
fn a_share_held_over_the_step_and_over_the_split_is_left_out_whole_each_time() {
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
    assert_eq!(left, [(BOSCHLTD[2], Some(HELD)), (BOSCHLTD[3], Some(HELD))]);
    let gone: Vec<u32> = cycles
        .iter()
        .flat_map(|cycle| cycle.trades.clone())
        .collect();
    let mut kept = ran.trades();
    kept.retain(|trade| !gone.contains(&trade.trade_id));
    assert!(kept.iter().all(|trade| gross(trade).abs() < 1_000));
    let days = ran.days();
    let known = days.iter().filter(|day| !day.status.is_gap());
    let daily: i64 = known.map(|day| day.gross_pnl.unwrap()).sum();
    assert_eq!(daily, kept.iter().map(gross).sum::<i64>());
    assert_eq!(ran.equity().last().unwrap().equity, daily);
    let said = format!("2 positions {SAID}");
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
    let told = ran.events("cycle_left_out");
    assert_eq!(told.len(), 2);
    assert!(told.iter().all(|(_, detail)| detail["reason"] == HELD));
    assert_eq!(dates(&ran.events("held_across_split")), BOSCHLTD[3..5]);
}

#[test]
fn the_days_after_the_split_equal_those_of_a_run_that_starts_there() {
    let stock = moving();
    let document = overnight("BOSCHLTD", json!([equity()]));
    let rows = [twentyfold(true)];
    let ran = stock.ran(&document, RANGE, &rows);
    let after = stock.ran(&document, (BOSCHLTD[4], BOSCHLTD[5]), &rows);
    let mut days: Vec<DailyRow> = ran.days();
    days.retain(|day| day.date >= BOSCHLTD[4]);
    assert_eq!(days, after.days());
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
    assert_eq!(dates(&ran.events("split_crossed")), BOSCHLTD[3..5]);
}

#[test]
fn a_sweep_s_trial_leaves_out_what_its_own_run_leaves_out() {
    let stock = moving();
    let rows = [twentyfold(true)];
    let json = overnight("BOSCHLTD", json!([equity()]));
    let own = stock.ran(&json, RANGE, &rows);
    let fields = ohlc_fields(RANGE.0, RANGE.1);
    let root = stock.root.path();
    let catalogue = stock_catalogue_of("BOSCHLTD", &stock.bench, root, &fields).with_splits(&rows);
    let (document, folder) = (read_only(&json), tempfile::tempdir().unwrap());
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
        &Extras::default(),
        &trials,
        1,
        (&mut |_| {}, &mut |_, summary| {
            labels = summary.metrics.labels.clone()
        }),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(labels, own.labels);
    for file in ["trades.parquet", "daily.parquet", "run.json"] {
        let bytes = |folder: &Path| std::fs::read(folder.join(file)).unwrap();
        assert_eq!(bytes(folder.path()), bytes(own.folder.path()), "{file}");
    }
}
