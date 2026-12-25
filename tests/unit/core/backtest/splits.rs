#[path = "split_days/held.rs"]
mod held;
#[path = "split_days/labels.rs"]
mod labels;
#[path = "split_days/scaled.rs"]
mod scaled;
#[path = "split_days/seconds.rs"]
mod seconds;
#[path = "split_days/stood_in.rs"]
mod stood_in;
#[path = "split_days/support.rs"]
mod support;
#[path = "split_days/sweeps.rs"]
mod sweeps;
#[path = "split_days/told.rs"]
mod told;
#[path = "split_days/unchanged.rs"]
mod unchanged;

use super::*;
use crate::backtest::ohlc_stock_support::{equity, future, option};
use crate::backtest::support::read_only;
use crate::candles::scaled_days as files;
use crate::tables::DayKind;
use files::Scaled;
use serde_json::Value;
use support::*;
use time::macros::date;

const NOVEMBER: Date = TECHM[0];
const LOT: i64 = 1_200;
const WORDS: &str = "TECHM: before its 1:1 bonus of 2026-11-30; its shares, futures and options are on two price scales";

fn techm() -> Stock {
    let days = TECHM.map(|date| Scaled {
        date,
        cash: 90_000,
        future: Some(match date == NOVEMBER {
            true => (NOVEMBER, 178_000),
            false => (DECEMBER, 90_200),
        }),
        chain: Some((
            DECEMBER,
            90_000,
            if date >= TECHM[4] { 3_520 } else { 7_040 },
        )),
    });
    Stock::new("TECHM", LOT as i32, &days)
}

fn boschltd() -> Stock {
    let days = BOSCHLTD.map(|date| {
        let price = match date >= BOSCHLTD[3] {
            true => 280_000,
            false => 5_605_000,
        };
        Scaled {
            date,
            cash: price,
            future: Some((DECEMBER, price + 1_000)),
            chain: None,
        }
    });
    Stock::new("BOSCHLTD", 500, &days)
}

fn opened(ran: &Ran) -> Vec<(Date, i64, i64)> {
    let fills = ran.fills();
    let opened = fills.iter().filter(|fill| fill.opens);
    opened
        .map(|fill| (fill.date, fill.fill_price, fill.quantity))
        .collect()
}

#[test]
fn an_option_at_twice_its_price_for_the_new_lot_is_left_out_by_name_until_the_split() {
    let stock = techm();
    let legs = json!([option("ce", "CE", "sell"), option("pe", "PE", "sell")]);
    let document = intraday("TECHM", legs);
    let range = (TECHM[1], TECHM[5]);
    let silent = opened(&stock.ran(&document, range, &[]));
    let doubled: Vec<_> = silent.iter().filter(|row| row.0 < TECHM[4]).collect();
    assert_eq!(doubled.len(), 6);
    assert!(doubled.iter().all(|row| row.1 > 6_900 && row.2 == LOT));
    let ran = stock.ran(&document, range, &[bonus(true)]);
    assert_eq!(ran.traded(), TECHM[4..]);
    let named: Vec<_> = TECHM[1..4]
        .iter()
        .map(|date| (*date, "before_split", WORDS))
        .collect();
    assert_eq!(ran.left_out(), named);
    let said = "3 days left out: TECHM before its 1:1 bonus of 2026-11-30".to_string();
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
    let after = stock.ran(&document, (TECHM[4], TECHM[5]), &[bonus(true)]);
    assert_eq!(ran.fills(), after.fills());
    assert_eq!(ran.days()[3..], after.days()[..]);
    assert!(after.left_out().is_empty());
    assert!(!after.labels.iter().any(|label| label.contains("TECHM")));
}

#[test]
fn a_future_of_twenty_times_its_contract_is_left_out_until_the_split() {
    let stock = boschltd();
    let document = intraday("BOSCHLTD", json!([future()]));
    let range = (BOSCHLTD[0], BOSCHLTD[5]);
    let silent = stock.ran(&document, range, &[]);
    assert_eq!(opened(&silent)[0].2, 500);
    assert_eq!(silent.traded(), BOSCHLTD);
    let ran = stock.ran(&document, range, &[twentyfold(true)]);
    assert_eq!(ran.traded(), BOSCHLTD[4..]);
    assert_eq!(ran.left_out().len(), 4);
    let words = "BOSCHLTD: before its 20-for-1 split of 2026-12-23";
    assert!(ran.left_out().iter().all(|out| out.2.starts_with(words)));
}

#[test]
fn a_future_that_expires_before_the_split_settles_at_the_price_its_share_traded_at() {
    let stock = techm();
    let mut document = overnight("TECHM", json!([future()]));
    document["timing"]["entry"]["at"] = json!("09:16:00");
    let range = (NOVEMBER, TECHM[5]);
    let silent = stock.ran(&document, range, &[]).trades()[0].clone();
    assert_eq!(silent.exit_price, Some(90_000));
    assert!(silent.entry_price > 170_000);
    let ran = stock.ran(&document, range, &[bonus(true)]);
    assert_eq!(ran.left_out().len(), 3);
    let trades = ran.trades();
    assert_eq!(trades[0].entry_price, silent.entry_price);
    assert_eq!(trades[0].exit_price, Some(180_000));
    assert!(trades[1..].iter().all(|trade| trade.entry_date >= TECHM[4]));
}

#[test]
fn the_shares_and_the_future_together_are_left_out_as_the_future_alone_is() {
    let document = intraday("TECHM", json!([equity(), future()]));
    let ran = techm().ran(&document, (TECHM[0], TECHM[5]), &[bonus(true)]);
    assert_eq!(ran.traded(), [TECHM[0], TECHM[4], TECHM[5]]);
    assert_eq!(ran.left_out().len(), 3);
}

#[test]
fn a_strategy_of_the_shares_that_reads_the_future_is_left_out_too() {
    let mut document = intraday("TECHM", json!([equity()]));
    let asks = |document: &Value| reads_derivatives(&read_only(document));
    assert!(!asks(&document));
    document["timing"]["entry"] = json!({ "between": ["09:16:00", "14:00:00"] });
    let entered = |expr: &str| json!({ "type": "condition", "expr": expr, "max_entries": 1 });
    document["entry"] = entered("spot > 1");
    assert!(!asks(&document));
    document["entry"] = entered("future(\"current\").ltp > spot");
    assert!(asks(&document));
}

#[test]
fn the_shares_alone_within_the_day_keep_every_day_and_every_fill() {
    let stock = boschltd();
    let document = intraday("BOSCHLTD", json!([equity()]));
    let range = (BOSCHLTD[0], BOSCHLTD[5]);
    let plain = stock.ran(&document, range, &[]);
    let ran = stock.ran(&document, range, &[twentyfold(true)]);
    assert_eq!(ran.traded(), BOSCHLTD);
    assert_eq!(ran.fills(), plain.fills());
    assert_eq!(ran.trades(), plain.trades());
    assert_eq!(ran.days(), plain.days());
    assert_eq!(ran.labels, plain.labels);
    assert!(ran.left_out().is_empty());
}

#[test]
fn a_day_before_two_splits_is_named_by_the_first_after_it() {
    let earlier = StockSplit {
        first_day: TECHM[2],
        id: 9,
        ..bonus(true)
    };
    let document = read_only(&intraday("TECHM", json!([future()])));
    let splits = Splits::new(&document, &[bonus(true), earlier.clone()], &[]);
    let named = |date: Date| Some(splits.ahead_of(date)?.first_day);
    assert_eq!(named(TECHM[1]), Some(TECHM[2]));
    assert_eq!(named(TECHM[2]), Some(TECHM[4]));
    assert_eq!(named(TECHM[4]), None);
    assert_eq!(splits.unread_before(TECHM[3]), Some(&earlier));
    assert_eq!(splits.unread_before(TECHM[1]), None);
}

#[test]
fn a_step_is_the_split_s_own_fall_within_ten_sessions_before_it() {
    let document = read_only(&intraday("BOSCHLTD", json!([equity()])));
    let republic = HolidayRow {
        date: date!(2026 - 12 - 15),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    let splits = Splits::new(&document, &[twentyfold(true)], &[republic]);
    let fallen = Some((5_605_200, 280_300));
    let crossed = |to: Date, prices, met| {
        let from = to.previous_day().unwrap();
        splits.crossed(Night { from, to, prices }, met).is_some()
    };
    let (step, split) = (BOSCHLTD[3], BOSCHLTD[4]);
    assert!(crossed(step, fallen, None));
    assert!(crossed(date!(2026 - 12 - 08), fallen, None));
    assert!(!crossed(date!(2026 - 12 - 07), fallen, None));
    for other in [
        None,
        Some((280_300, 5_605_200)),
        Some((5_605_200, 5_268_900)),
        Some((5_605_200, 1_401_300)),
        Some((0, 280_300)),
        Some((5_605_200, 0)),
        Some((0, 0)),
    ] {
        assert!(!crossed(step, other, None), "{other:?}");
        assert!(crossed(split, other, None), "{other:?}");
        assert!(!crossed(split, other, Some(split)), "{other:?}");
    }
    assert!(!crossed(step, fallen, Some(split)));
    assert!(crossed(split, fallen, Some(split)));
    assert!(!crossed(BOSCHLTD[5], fallen, None));
}

#[test]
fn a_range_wholly_before_the_split_runs_no_day_and_says_why() {
    let document = intraday("TECHM", json!([future()]));
    let ran = techm().ran(&document, (TECHM[1], TECHM[3]), &[bonus(true)]);
    assert_eq!(ran.left_out().len(), 3);
    assert!(ran.fills().is_empty());
    let said = "3 days left out: TECHM before its 1:1 bonus of 2026-11-30".to_string();
    assert!(ran.labels.contains(&said), "{:?}", ran.labels);
}
