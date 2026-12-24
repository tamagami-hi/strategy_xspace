#[path = "split_days/files.rs"]
mod files;
#[path = "split_days/held.rs"]
mod held;
#[path = "split_days/seconds.rs"]
mod seconds;
#[path = "split_days/support.rs"]
mod support;

use super::*;
use crate::backtest::ohlc_stock_support::{equity, future, option};
use crate::backtest::support::read_only;
use files::Scaled;
use serde_json::Value;
use support::*;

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
fn a_future_that_would_settle_against_the_adjusted_cash_is_never_entered() {
    let stock = techm();
    let mut document = overnight("TECHM", json!([future()]));
    document["timing"]["entry"]["at"] = json!("09:16:00");
    let range = (NOVEMBER, TECHM[5]);
    let silent = stock.ran(&document, range, &[]).trades()[0].clone();
    assert_eq!(silent.exit_price, Some(90_000));
    assert!(silent.entry_price > 170_000);
    let ran = stock.ran(&document, range, &[bonus(true)]);
    assert_eq!(ran.left_out().len(), 4);
    let trades = ran.trades();
    assert!(trades.iter().all(|trade| trade.entry_date >= TECHM[4]));
}

#[test]
fn the_shares_and_the_future_together_are_left_out_as_the_future_alone_is() {
    let document = intraday("TECHM", json!([equity(), future()]));
    let ran = techm().ran(&document, (TECHM[0], TECHM[5]), &[bonus(true)]);
    assert_eq!(ran.traded(), TECHM[4..]);
    assert_eq!(ran.left_out().len(), 4);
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
fn a_proposed_split_changes_no_row_and_is_named() {
    let stock = techm();
    let document = intraday("TECHM", json!([future()]));
    let range = (TECHM[1], TECHM[5]);
    let plain = stock.ran(&document, range, &[]);
    let ran = stock.ran(&document, range, &[bonus(false)]);
    for file in ["fills", "trades", "daily", "events", "equity", "path"] {
        let bytes = |ran: &Ran| {
            let file = ran.folder.path().join(format!("{file}.parquet"));
            std::fs::read(file).unwrap()
        };
        assert_eq!(bytes(&ran), bytes(&plain), "{file}");
    }
    let said = "a bonus of TECHM on 2026-11-30 is proposed and not confirmed";
    let is_new = |label: &&String| !plain.labels.contains(label);
    let added: Vec<&String> = ran.labels.iter().filter(is_new).collect();
    assert_eq!(added, [said]);
    assert_eq!(ran.record.splits, Some(vec![bonus(false)]));
    let after = stock.ran(&document, (TECHM[4], TECHM[5]), &[bonus(false)]);
    assert!(!after.labels.iter().any(|label| label == said));
}

#[test]
fn a_stock_without_a_row_writes_the_same_bytes_whatever_another_s_row_says() {
    let stock = techm();
    let document = intraday("TECHM", json!([future()]));
    let range = (TECHM[1], TECHM[5]);
    let plain = stock.ran(&document, range, &[]);
    let other = stock.ran(&document, range, &[twentyfold(true)]);
    let run = |ran: &Ran| std::fs::read(ran.folder.path().join("run.json")).unwrap();
    assert_eq!(run(&plain), run(&other));
    assert!(plain.record.splits.is_none());
    assert_eq!(plain.fills(), other.fills());
}

#[test]
fn a_day_before_two_splits_is_named_by_the_first_after_it() {
    let earlier = StockSplit {
        first_day: TECHM[2],
        id: 9,
        ..bonus(true)
    };
    let document = read_only(&intraday("TECHM", json!([future()])));
    let splits = Splits::new(&document, &[bonus(true), earlier.clone()]);
    let named = |date: Date| Some(splits.leaves_out(date)?.fields["first_day"].clone());
    assert_eq!(named(TECHM[1]), Some(TECHM[2].to_string()));
    assert_eq!(named(TECHM[2]), Some(TECHM[4].to_string()));
    assert_eq!(named(TECHM[4]), None);
    assert_eq!(splits.unread_before(TECHM[3]), Some(&earlier));
    assert_eq!(splits.unread_before(TECHM[1]), None);
}
