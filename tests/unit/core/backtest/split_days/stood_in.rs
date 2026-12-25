use super::scaled::{DAYS, FUTURE, NOVEMBER, RANGE, doubled, stock_at};
use super::support::*;
use crate::backtest::ohlc_stock_support::{future, option};
use crate::splits::{SplitEvent, StockSplit};
use crate::tables::LotSizeRow;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const NEW_LOT: i32 = 500;
const OLD_LOT: i64 = 250;

fn moved(row: &LotSizeRow, lot_size: i32, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        lot_size,
        first_expiry,
        ..row.clone()
    }
}

fn lots_after_the_split(mut stock: Stock, lot_size: i32) -> Stock {
    let traded = |row: &LotSizeRow| row.underlying == "TECHM" && row.id != 971;
    for row in stock.bench.lot_sizes.iter_mut().filter(|row| traded(row)) {
        *row = moved(row, lot_size, DECEMBER);
    }
    stock
}

fn legs() -> Value {
    json!([future(), option("ce", "CE", "sell")])
}

fn unscaled() -> Stock {
    stock_at(1.0, &[(NOVEMBER, FUTURE, 0), (DECEMBER, FUTURE, 0)])
}

fn quantities(ran: &Ran) -> BTreeSet<i64> {
    ran.fills().iter().map(|fill| fill.quantity).collect()
}

fn named(ran: &Ran) -> Vec<&str> {
    let each = ran.labels.iter().map(String::as_str);
    each.filter(|label| label.starts_with("Stand-in lot") || label.starts_with("No lot"))
        .collect()
}

fn event(event: SplitEvent) -> StockSplit {
    StockSplit {
        event: Some(event),
        new_shares: 5,
        old_shares: 4,
        ..bonus(true)
    }
}

#[test]
fn a_lot_from_after_a_bonus_is_halved_for_the_contracts_before_it() {
    let document = intraday("TECHM", legs());
    let own = doubled().ran(&document, RANGE, &[bonus(true)]);
    let stock = lots_after_the_split(doubled(), NEW_LOT);
    let ran = stock.ran(&document, RANGE, &[bonus(true)]);
    assert_eq!(quantities(&ran), BTreeSet::from([OLD_LOT]));
    assert_eq!(ran.fills(), own.fills());
    let said = |kind: &str| {
        format!(
            "Stand-in lot size: TECHM {kind} 250, really 500 from the contract expiring 2026-12-29, after its 1:1 bonus of 2026-11-30, used for the contract expiring 2026-11-24"
        )
    };
    assert_eq!(named(&ran), [said("options"), said("futures")]);
}

#[test]
fn no_day_trades_a_lot_that_cannot_be_carried_back_and_each_is_left_out_by_name() {
    let document = intraday("TECHM", legs());
    let cases = [
        (event(SplitEvent::Rights), NEW_LOT, "rights issue"),
        (event(SplitEvent::Demerger), NEW_LOT, "demerger"),
        (bonus(true), 505, "1:1 bonus"),
    ];
    for (split, lot, words) in cases {
        let stock = lots_after_the_split(unscaled(), lot);
        let ran = stock.ran(&document, RANGE, &[split]);
        assert!(ran.fills().is_empty(), "{words}");
        let why = format!(
            "TECHM: no lot size for its contract expiring 2026-11-24: the first one entered, from the contract expiring 2026-12-29, cannot be carried back over its {words} of 2026-11-30"
        );
        let expected = DAYS.map(|date| (date, "before_split", why.as_str()));
        assert_eq!(ran.left_out(), expected);
        let of = |kind: &str| {
            format!(
                "No lot size for TECHM {kind}, the contract expiring 2026-11-24: the first one entered, from the contract expiring 2026-12-29, cannot be carried back over its {words} of 2026-11-30, so every day that trades one of them is left out too"
            )
        };
        assert_eq!(named(&ran), [of("options"), of("futures")]);
        let label = format!("2 days left out: TECHM before its {words} of 2026-11-30");
        assert!(ran.labels.contains(&label), "{:?}", ran.labels);
    }
}

#[test]
fn a_strategy_of_the_shares_alone_keeps_the_days_no_lot_can_be_carried_to() {
    let stock = lots_after_the_split(unscaled(), NEW_LOT);
    let shares = json!([crate::backtest::ohlc_stock_support::equity()]);
    let document = intraday("TECHM", shares);
    let ran = stock.ran(&document, RANGE, &[event(SplitEvent::Demerger)]);
    assert_eq!(ran.traded(), DAYS);
    assert_eq!(named(&ran), Vec::<&str>::new());
    assert_eq!(ran.record.stand_ins, None);
}

#[test]
fn a_proposed_bonus_takes_nothing_off_a_stand_in_lot_and_the_run_names_it() {
    let stock = lots_after_the_split(unscaled(), NEW_LOT);
    let ran = stock.ran(&intraday("TECHM", legs()), RANGE, &[bonus(false)]);
    assert_eq!(quantities(&ran), BTreeSet::from([i64::from(NEW_LOT)]));
    let words = "used for the contract expiring 2026-11-24; its 1:1 bonus of 2026-11-30 is proposed and not confirmed, so it is not taken off this lot";
    assert_eq!(named(&ran).len(), 2);
    assert!(
        named(&ran).iter().all(|said| said.ends_with(words)),
        "{:?}",
        named(&ran)
    );
    let proposed = "a bonus of TECHM on 2026-11-30 is proposed and not confirmed";
    assert!(ran.labels.iter().any(|label| label == proposed));
    assert!(date!(2026 - 11 - 30) > RANGE.1);
}
