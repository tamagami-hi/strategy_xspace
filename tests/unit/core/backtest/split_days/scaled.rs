use super::files::{Scaled, write_chain, write_futures};
use super::held::trial_over;
use super::support::*;
use crate::backtest::ohlc_stock_support::{equity, future, option};
use crate::backtest::ohlc_support::leg;
use crate::instrument::InstrumentKey;
use crate::splits::{SplitEvent, SplitKind, StockSplit};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

pub(super) const DAYS: [Date; 2] = [date!(2026 - 11 - 19), date!(2026 - 11 - 20)];
pub(super) const NOVEMBER: Date = date!(2026 - 11 - 24);
pub(super) const TRADED: i64 = 297_706;
pub(super) const FUTURE: i64 = 297_900;
const PREMIUM: i64 = 5_000;
const LOT: i32 = 250;
const SPLIT: &str = "TECHM: before its 1:1 bonus of 2026-11-30; ";

fn strikes() -> Vec<i64> {
    (0..=62).map(|step| 244_000 + step * 2_000).collect()
}

pub(super) fn stock_at(ratio: f64, futures: &[(Date, i64, u64)]) -> Stock {
    let cash = (TRADED as f64 / ratio).round() as i64;
    let days = DAYS.map(|date| Scaled {
        date,
        cash,
        future: None,
        chain: None,
    });
    let stock = Stock::new("TECHM", LOT, &days);
    for date in DAYS {
        write_futures(stock.root.path(), "TECHM", date, futures);
        let chain = (NOVEMBER, &strikes()[..], PREMIUM);
        write_chain(stock.root.path(), "TECHM", (date, cash), chain);
    }
    stock
}

pub(super) fn doubled() -> Stock {
    stock_at(2.0, &[(NOVEMBER, FUTURE, 0), (DECEMBER, FUTURE, 0)])
}

pub(super) fn straddle() -> Value {
    intraday(
        "TECHM",
        json!([option("ce", "CE", "sell"), option("pe", "PE", "sell")]),
    )
}

fn sold(ran: &Ran) -> BTreeSet<i64> {
    let keys = ran.fills().into_iter().map(|fill| fill.key);
    keys.map(|key: InstrumentKey| i64::from(key.strike_paise()))
        .collect()
}

pub(super) const RANGE: (Date, Date) = (DAYS[0], DAYS[1]);

#[test]
fn a_day_before_the_split_sells_the_strike_its_share_traded_at() {
    let stock = doubled();
    let silent = stock.ran(&straddle(), RANGE, &[]);
    assert!(!sold(&silent).contains(&298_000));
    let ran = stock.ran(&straddle(), RANGE, &[bonus(true)]);
    assert_eq!(sold(&ran), BTreeSet::from([298_000]));
    assert_eq!(ran.traded(), DAYS);
    assert!(ran.left_out().is_empty());
    let days = ran.days();
    assert!(days.iter().all(|day| day.spot_open == Some(TRADED)));
    assert!(days.iter().all(|day| day.vix_open == Some(1_250)));
    let sizes: BTreeSet<i64> = ran.fills().iter().map(|fill| fill.quantity).collect();
    assert_eq!(sizes, BTreeSet::from([i64::from(LOT)]));
}

#[test]
fn a_rule_on_the_share_and_a_share_leg_see_the_traded_price() {
    let stock = doubled();
    let mut document = intraday("TECHM", json!([equity(), future()]));
    document["timing"]["entry"] = json!({ "between": ["09:16:00", "14:00:00"] });
    document["entry"] = json!({
        "type": "condition",
        "expr": "spot > 2900 and bar(spot, \"5m\").close > 2900", "max_entries": 1,
    });
    assert!(stock.ran(&document, RANGE, &[]).fills().is_empty());
    let ran = stock.ran(&document, RANGE, &[bonus(true)]);
    let fills = ran.fills();
    let shares = fills.iter().find(|fill| fill.key.expiry().is_none());
    let near = shares.unwrap().fill_price - TRADED;
    assert!(near.abs() < 100, "{near}");
}

#[test]
fn a_file_that_was_never_adjusted_runs_as_it_is_held() {
    let stock = stock_at(1.0, &[(NOVEMBER, FUTURE, 0)]);
    let plain = stock.ran(&straddle(), RANGE, &[]);
    let ran = stock.ran(&straddle(), RANGE, &[bonus(true)]);
    assert_eq!(ran.fills(), plain.fills());
    assert_eq!(ran.days(), plain.days());
    assert_eq!(sold(&ran), BTreeSet::from([298_000]));
}

#[test]
fn the_contract_that_lives_through_the_split_is_left_out_and_the_one_before_it_is_not() {
    let stock = doubled();
    let far = |slot: &str| {
        let slot = json!({ "type": "future", "slot": slot });
        intraday("TECHM", json!([leg("fut", slot, "buy", Value::Null)]))
    };
    let near = stock.ran(&far("current"), RANGE, &[bonus(true)]);
    assert_eq!(near.traded(), DAYS);
    let ran = stock.ran(&far("mid"), RANGE, &[bonus(true)]);
    assert!(ran.fills().is_empty());
    let words = format!("{SPLIT}its shares, futures and options are on two price scales");
    let named = DAYS.map(|date| (date, "before_split", words.as_str()));
    assert_eq!(ran.left_out(), named);
}

#[test]
fn a_day_no_confirmed_ratio_explains_is_left_out_by_name() {
    let stock = stock_at(1.5, &[(NOVEMBER, FUTURE, 0)]);
    let ran = stock.ran(&straddle(), RANGE, &[bonus(true)]);
    assert!(ran.fills().is_empty());
    let out = ran.left_out();
    let words = format!(
        "{SPLIT}its future opened at 1.501 times its share, which no confirmed split explains"
    );
    assert_eq!(out[0], (DAYS[0], "before_split", words.as_str()));
    let said = "2 days left out: TECHM before its 1:1 bonus of 2026-11-30".to_string();
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
}

#[test]
fn a_row_dated_too_early_leaves_its_days_out_and_says_so() {
    let early = StockSplit {
        first_day: DAYS[0],
        ..bonus(true)
    };
    let ran = doubled().ran(&straddle(), RANGE, std::slice::from_ref(&early));
    assert!(ran.fills().is_empty());
    let words = "TECHM: its future opened at 2.001 times its share, as before its 1:1 bonus of 2026-11-19, so that row's first day is too early";
    assert_eq!(
        ran.left_out(),
        DAYS.map(|date| (date, "before_split", words))
    );
    let said = "2 days left out: TECHM's 1:1 bonus of 2026-11-19 is dated too early".to_string();
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
    let true_to_its_day = stock_at(1.0, &[(NOVEMBER, FUTURE, 0)]);
    let ran = true_to_its_day.ran(&straddle(), RANGE, &[early]);
    assert_eq!(ran.traded(), DAYS);
    assert_eq!(ran.record.share_scales, None);
}

#[test]
fn a_scale_known_only_after_the_first_decision_leaves_the_day_out() {
    let stock = stock_at(2.0, &[(NOVEMBER, FUTURE, 6)]);
    let entering = |at: &str| {
        let mut document = straddle();
        document["timing"]["entry"]["at"] = json!(at);
        stock.ran(&document, RANGE, &[bonus(true)])
    };
    let early = entering("09:21:00");
    let words = format!(
        "{SPLIT}its future traded later than its share, so the scale is known from 09:21:15, after this strategy's first decision at 09:21:00"
    );
    assert_eq!(
        early.left_out()[0],
        (DAYS[0], "before_split", words.as_str())
    );
    let expiries = early.record.chain_expiries.as_ref().unwrap();
    assert!(expiries.is_empty(), "a day left out names no expiry");
    let after = entering("09:22:00");
    assert_eq!(after.traded(), DAYS);
    assert_eq!(sold(&after), BTreeSet::from([298_000]));
    let mut held = overnight("TECHM", json!([option("ce", "CE", "sell")]));
    held["timing"]["entry"]["at"] = json!("15:00:00");
    let ran = stock.ran(&held, RANGE, &[bonus(true)]);
    assert!(ran.left_out()[0].2.ends_with("first decision at 09:15:00"));
}

#[test]
fn a_demerger_s_days_run_once_it_is_confirmed() {
    let demerger = |confirmed| StockSplit {
        new_shares: 13_317,
        old_shares: 5_000,
        kind: Some(SplitKind::Split),
        event: Some(SplitEvent::Demerger),
        ..bonus(confirmed)
    };
    let stock = stock_at(2.6634, &[(NOVEMBER, FUTURE, 0)]);
    let proposed = stock.ran(&straddle(), RANGE, &[demerger(false)]);
    assert!(!sold(&proposed).contains(&298_000));
    let ran = stock.ran(&straddle(), RANGE, &[demerger(true)]);
    assert_eq!(sold(&ran), BTreeSet::from([298_000]));
    assert_eq!(ran.traded(), DAYS);
}

#[test]
fn a_sweep_s_trial_on_scaled_days_writes_what_its_own_run_writes() {
    let (stock, document, rows) = (doubled(), straddle(), [bonus(true)]);
    let own = stock.ran(&document, RANGE, &rows);
    let (folder, labels) = trial_over(&stock, &document, &rows, RANGE);
    assert_eq!(labels, own.labels);
    assert_eq!(own.traded(), DAYS);
    for file in ["trades.parquet", "daily.parquet", "run.json"] {
        let bytes = |folder: &std::path::Path| std::fs::read(folder.join(file)).unwrap();
        assert_eq!(bytes(folder.path()), bytes(own.folder.path()), "{file}");
    }
}

#[test]
fn a_position_taken_before_the_split_s_month_and_held_over_the_split_is_left_out_whole() {
    let stock = super::techm();
    let document = overnight("TECHM", json!([equity(), future()]));
    let ran = stock.ran(&document, (TECHM[0], TECHM[5]), &[bonus(true)]);
    let left: Vec<Date> = ran.left_out().iter().map(|out| out.0).collect();
    assert_eq!(left, TECHM[1..4]);
    let cycles = ran.record.left_out_cycles.clone().unwrap();
    assert_eq!(cycles[0].entered, TECHM[0]);
    let held = "held across its 1:1 bonus of 2026-11-30";
    assert_eq!(cycles[0].reason.as_deref(), Some(held));
    let kept = ran.days().into_iter().filter(|day| !day.status.is_gap());
    assert!(
        kept.filter_map(|day| day.gross_pnl)
            .all(|day| day.abs() < 1_000_000)
    );
}
