use super::scaled::{DAYS, FUTURE, NOVEMBER, RANGE, doubled, stock_at};
use super::support::*;
use crate::backtest::ohlc_stock_support::{future, option, stock_catalogue_of};
use crate::backtest::ohlc_support::{candles, ohlc_fields};
use crate::backtest::stood_in::tests::support::{charges_from, stood};
use crate::backtest::stood_in::{catalogue_of_both, kinds_charged, stand_ins_of};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::catalogue::object::Catalogue;
use crate::exchange::Exchange;
use crate::splits::{SplitEvent, StockSplit};
use crate::stand_ins::OnADay;
use crate::tables::{InstrumentKind, LotSizeRow};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const NEW_LOT: i32 = 500;
const OLD_LOT: i64 = 250;
const JANUARY: Date = date!(2027 - 01 - 28);
const MARCH: Date = date!(2027 - 03 - 30);

fn moved(row: &LotSizeRow, lot_size: i32, first_expiry: Date) -> LotSizeRow {
    LotSizeRow {
        lot_size,
        first_expiry,
        ..row.clone()
    }
}

fn lots_after_the_split(stock: Stock, lot_size: i32) -> Stock {
    lots_from(stock, lot_size, DECEMBER)
}

fn lots_from(mut stock: Stock, lot_size: i32, first_expiry: Date) -> Stock {
    let traded = |row: &LotSizeRow| row.underlying == "TECHM" && row.id != 971;
    for row in stock.bench.lot_sizes.iter_mut().filter(|row| traded(row)) {
        *row = moved(row, lot_size, first_expiry);
    }
    stock
}

fn listing(ratio: f64, expiries: &[Date]) -> Stock {
    let listed: Vec<_> = expiries.iter().map(|expiry| (*expiry, FUTURE, 0)).collect();
    lots_from(stock_at(ratio, &listed), NEW_LOT, MARCH)
}

fn listing_three(ratio: f64) -> Stock {
    listing(ratio, &[NOVEMBER, DECEMBER, JANUARY])
}

fn catalogue_of(stock: &Stock, rows: &[StockSplit]) -> Catalogue {
    let fields = ohlc_fields(RANGE.0, RANGE.1);
    let found = stock_catalogue_of("TECHM", &stock.bench, stock.root.path(), &fields);
    found.with_splits(rows)
}

fn future_at(slot: &str) -> Value {
    let mut leg = future();
    leg["id"] = json!(slot);
    leg["instrument"]["slot"] = json!(slot);
    leg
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

#[test]
fn a_run_names_the_lot_of_each_future_it_trades_and_of_no_other_the_day_lists() {
    let traded = [("current", NOVEMBER), ("mid", DECEMBER), ("far", JANUARY)];
    for (slot, expiry) in traded {
        let document = intraday("TECHM", json!([future_at(slot)]));
        let ran = listing_three(1.0).ran(&document, RANGE, &[]);
        assert_eq!(ran.traded(), DAYS);
        let said = format!(
            "Stand-in lot size: TECHM futures 500, really from the contract expiring 2027-03-30, used for the contract expiring {expiry}"
        );
        assert_eq!(named(&ran), [said], "{slot}");
        let kept = ran.record.stand_ins.as_ref().unwrap();
        let kept = kept.lot_sizes.iter().map(|lot| (lot.from, lot.to));
        assert_eq!(kept.collect::<Vec<_>>(), [(expiry, expiry)], "{slot}");
    }
    let expired = listing(1.0, &[date!(2026 - 10 - 27), NOVEMBER, DECEMBER, JANUARY]);
    let document = intraday("TECHM", json!([future_at("current")]));
    let ran = expired.ran(&document, RANGE, &[]);
    assert!(named(&ran)[0].ends_with("used for the contract expiring 2026-11-24"));
    let both = intraday("TECHM", json!([future_at("current"), future_at("far")]));
    let ran = listing_three(1.0).ran(&both, RANGE, &[]);
    assert_eq!(
        named(&ran),
        [
            "Stand-in lot size: TECHM futures 500, really from the contract expiring 2027-03-30, used for contracts expiring 2026-11-24 to 2027-01-28"
        ]
    );
}

#[test]
fn a_run_of_the_current_future_before_a_bonus_names_the_halved_lot_alone() {
    let document = intraday("TECHM", json!([future_at("current")]));
    let ran = listing_three(2.0).ran(&document, RANGE, &[bonus(true)]);
    assert_eq!(quantities(&ran), BTreeSet::from([OLD_LOT]));
    assert_eq!(
        named(&ran),
        [
            "Stand-in lot size: TECHM futures 250, really 500 from the contract expiring 2027-03-30, after its 1:1 bonus of 2026-11-30, used for the contract expiring 2026-11-24"
        ]
    );
    let demerged = listing_three(1.0).ran(&document, RANGE, &[event(SplitEvent::Demerger)]);
    let gaps = demerged.record.stand_ins.unwrap().no_lot;
    let gaps = gaps.iter().map(|gap| (gap.from, gap.to));
    assert_eq!(gaps.collect::<Vec<_>>(), [(NOVEMBER, NOVEMBER)]);
}

#[test]
fn a_day_names_its_stand_ins_in_the_words_and_the_order_of_its_run() {
    let document = intraday("TECHM", legs());
    let mut stock = lots_after_the_split(doubled(), NEW_LOT);
    stock.bench.charges = charges_from(&stock.bench.charges, DECEMBER);
    let day = (DAYS[0], DAYS[0]);
    let ran = stock.ran(&document, day, &[bonus(true)]);
    let run = stood(&ran.labels);
    assert_eq!(run.len(), 4, "{run:?}");
    let document = read_only(&document);
    let asked = OnADay {
        underlying: "TECHM",
        exchange: Exchange::Nse,
        date: DAYS[0],
        lot_sizes: &stock.bench.lot_sizes,
        charges: &stock.bench.charges,
        splits: &[bonus(true)],
    };
    let contracts = [
        (InstrumentKind::StockOption, NOVEMBER),
        (InstrumentKind::StockFuture, NOVEMBER),
    ];
    let own = asked.stand_ins(&contracts, &kinds_charged(&document));
    assert_eq!(own.sentences("TECHM"), run);
}

#[test]
fn a_hybrid_run_names_the_futures_of_both_its_sources_by_their_slots() {
    let named = |seconds: &Stock, minutes: &Stock, slot: &str| {
        let document = read_only(&intraday("TECHM", json!([future_at(slot)])));
        let own = [seconds, minutes].map(|stock| catalogue_of(stock, &[]));
        let both = catalogue_of_both(&document, &own[0], &own[1]).unwrap();
        let named = stand_ins_of(&document, &both).lot_sizes;
        let served = named.iter().map(|lot| (lot.lot_size, lot.from, lot.to));
        served.collect::<Vec<_>>()
    };
    let minutes = listing(1.0, &[NOVEMBER, DECEMBER]);
    let seconds = listing(1.0, &[DECEMBER, JANUARY]);
    let lot = NEW_LOT;
    assert_eq!(
        named(&seconds, &minutes, "current"),
        [(lot, NOVEMBER, DECEMBER)]
    );
    assert_eq!(named(&seconds, &minutes, "mid"), [(lot, DECEMBER, JANUARY)]);
    let own_rows = lots_from(listing(1.0, &[DECEMBER, JANUARY]), lot, DECEMBER);
    assert_eq!(
        named(&own_rows, &minutes, "current"),
        [(lot, NOVEMBER, NOVEMBER)]
    );
}

#[test]
fn a_day_left_without_a_lot_is_traded_once_a_row_of_its_own_is_entered() {
    let splits = [event(SplitEvent::Demerger)];
    let late = lots_after_the_split(unscaled(), NEW_LOT);
    let stale = catalogue_of(&late, &splits);
    let entered = lots_from(unscaled(), OLD_LOT as i32, NOVEMBER);
    let document = read_only(&intraday("TECHM", json!([future()])));
    let walked = candles(entered.root.path(), PathOrder::Adverse);
    let fields = ohlc_fields(RANGE.0, RANGE.1);
    let run = |catalogue: &Catalogue| {
        let bench = &entered.bench;
        let (folder, summary) = bench.run_with_catalogue(&document, fields, &walked, catalogue);
        Ran::of(folder, summary.unwrap().metrics.labels)
    };
    let (ran, own) = (run(&stale), run(&catalogue_of(&entered, &splits)));
    assert_eq!(quantities(&ran), BTreeSet::from([OLD_LOT]));
    assert_eq!(ran.fills(), own.fills());
    assert_eq!(ran.left_out(), own.left_out());
    assert_eq!(ran.labels, own.labels);
    assert_eq!(ran.record.stand_ins, None);
}
