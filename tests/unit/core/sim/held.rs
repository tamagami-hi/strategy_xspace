use super::*;
use crate::costs::charges::Tables;
use crate::exchange::Exchange;
use crate::results::fills::{FillReason, Side};
use crate::sim::day::Day;
use crate::sim::order::Context;
use crate::sim::quote::{Contract, Instrument};
use crate::sim::support::{CLOSE, OPEN, Script, context, order};
use crate::tables::{ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const INTRADAY_ROW: i64 = 11;
const DELIVERY_ROW: i64 = 12;
const FIRST: Date = date!(2026 - 10 - 29);
const NEXT: Date = date!(2026 - 10 - 30);
const NANO: i128 = 1_000_000_000;

fn rows() -> Vec<ChargeRow> {
    let row = |id, instrument_kind, rate_ppb| ChargeRow {
        id,
        exchange: Exchange::Nse,
        instrument_kind,
        component: ChargeComponent::ExchangeTxn,
        side: ChargeSide::Both,
        basis: ChargeBasis::Turnover,
        rate_ppb,
        applies_to: None,
        effective_from: FIRST,
        verified: true,
    };
    vec![
        row(INTRADAY_ROW, InstrumentKind::EquityIntraday, 1_000_000),
        row(DELIVERY_ROW, InstrumentKind::EquityDelivery, 2_000_000),
    ]
}

fn on(date: Date, rows: &[ChargeRow]) -> Context<'_> {
    Context {
        date,
        tables: Tables {
            charges: rows,
            plan: None,
        },
        ..context()
    }
}

fn stock() -> Instrument {
    Instrument {
        security_id: 500,
        contract: Contract::EquityDelivery {
            symbol: "M&M".into(),
        },
    }
}

fn buy(script: &mut Script, sim: &mut Sim<'_>, at: u64) {
    script.quote(stock(), at, 10_000, 9_990, 10_000);
    script.quote(stock(), at + 1, 10_000, 9_990, 10_000);
    script.at_now(at);
    let entry = order(stock(), 0, Side::Buy, FillReason::Entry);
    sim.decide(&*script, at, entry).unwrap();
    script.at_now(at + 1);
    sim.fill_pending(&*script, at + 1);
}

fn sell(script: &mut Script, sim: &mut Sim<'_>, at: u64) {
    script.quote(stock(), at, 11_000, 11_000, 11_010);
    script.quote(stock(), at + 1, 11_000, 11_000, 11_010);
    script.at_now(at);
    sim.exit(&*script, at, 0, FillReason::StopLoss).unwrap();
    script.at_now(at + 1);
    sim.fill_pending(&*script, at + 1);
}

fn exchange_txn(day: &Day) -> Vec<Option<i128>> {
    day.fills
        .iter()
        .map(|fill| fill.charges.exchange_txn)
        .collect()
}

#[test]
fn a_leg_that_may_be_held_and_closes_the_same_day_pays_intraday_on_both_fills() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    sell(&mut script, &mut sim, OPEN + 10);
    let day = sim.close_day();
    assert_eq!(
        exchange_txn(&day),
        [Some(650 * NANO), Some(715 * NANO)],
        "65 at 100.00 and 110.00 at 0.1% each"
    );
    assert_eq!(day.trades[0].charges, Some(1_365 * NANO));
    assert_eq!(day.totals.charges, Some(1_365));
    assert_eq!(day.totals.charge_rows, BTreeSet::from([INTRADAY_ROW]));
}

#[test]
fn a_leg_held_past_the_close_pays_delivery_on_its_entry_and_on_its_later_exit() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    let (first, carried, marked, _) = sim.carry_day(CLOSE, false);
    assert_eq!(exchange_txn(&first), [Some(1_300 * NANO)]);
    assert_eq!(first.totals.charges, Some(1_300));
    assert_eq!(first.totals.charge_rows, BTreeSet::from([DELIVERY_ROW]));
    let mut sim = Sim::new(on(NEXT, &rows), "M&M", 2, 1).resume(carried, marked);
    sell(&mut script, &mut sim, OPEN + 100);
    let (next, ..) = sim.carry_day(CLOSE, true);
    assert_eq!(exchange_txn(&next), [Some(1_430 * NANO)]);
    assert_eq!(next.trades[0].charges, Some(2_730 * NANO));
    assert_eq!(next.totals.charges, Some(1_430));
    assert_eq!(next.totals.charge_rows, BTreeSet::from([DELIVERY_ROW]));
}

#[test]
fn a_leg_opened_on_the_run_s_last_day_and_left_open_pays_delivery_on_its_entry() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    let (day, ..) = sim.carry_day(CLOSE, true);
    assert_eq!(exchange_txn(&day), [Some(1_300 * NANO)]);
    assert_eq!(day.totals.charges, Some(1_300));
    assert_eq!(day.trades[0].exit_ts, None);
}

#[test]
fn a_leg_closed_and_reopened_and_held_splits_into_an_intraday_and_a_delivery_trade() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    sell(&mut script, &mut sim, OPEN + 10);
    buy(&mut script, &mut sim, OPEN + 20);
    let (day, ..) = sim.carry_day(CLOSE, false);
    assert_eq!(
        exchange_txn(&day),
        [Some(650 * NANO), Some(715 * NANO), Some(1_300 * NANO)]
    );
    assert_eq!(day.trades[0].charges, Some(1_365 * NANO));
    assert_eq!(day.totals.charges, Some(2_665));
    assert_eq!(
        day.totals.charge_rows,
        BTreeSet::from([INTRADAY_ROW, DELIVERY_ROW])
    );
}

#[test]
fn an_exit_left_unfilled_at_the_close_did_not_close_the_leg_so_its_entry_stays_delivery() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    script.quote(stock(), OPEN + 10, 10_500, 0, 0);
    script.quote(stock(), OPEN + 11, 10_500, 0, 0);
    script.at_now(OPEN + 10);
    sim.exit(&script, OPEN + 10, 0, FillReason::TimeExit)
        .unwrap();
    script.at_now(OPEN + 11);
    sim.mark(&script, OPEN + 11);
    let day = sim.close_day();
    assert!(day.fills[1].unfilled_at_close);
    assert_eq!(exchange_txn(&day), [Some(1_300 * NANO), None]);
    assert_eq!(day.totals.charges, None);
    assert_eq!(day.totals.charge_rows, BTreeSet::from([DELIVERY_ROW]));
}

#[test]
fn an_exit_with_no_price_at_all_keeps_the_entry_s_charge_in_the_day() {
    let rows = rows();
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    buy(&mut script, &mut sim, OPEN);
    script.quote(stock(), OPEN + 10, 0, 0, 0);
    script.at_now(OPEN + 10);
    sim.exit(&script, OPEN + 10, 0, FillReason::TimeExit)
        .unwrap();
    let day = sim.close_day();
    assert_eq!(day.trades[0].exit_ts, None);
    assert_eq!(exchange_txn(&day), [Some(1_300 * NANO)]);
    assert_eq!(day.totals.charges, Some(1_300));
}

#[test]
fn a_leg_on_an_intraday_contract_is_charged_at_each_fill_as_before() {
    let rows = rows();
    let intraday = Instrument {
        contract: Contract::EquityIntraday {
            symbol: "M&M".into(),
        },
        ..stock()
    };
    let mut script = Script::default();
    let mut sim = Sim::new(on(FIRST, &rows), "M&M", 1, 1);
    script.quote(intraday.clone(), OPEN, 10_000, 9_990, 10_000);
    script.quote(intraday.clone(), OPEN + 1, 10_000, 9_990, 10_000);
    script.at_now(OPEN);
    let entry = order(intraday, 0, Side::Buy, FillReason::Entry);
    sim.decide(&script, OPEN, entry).unwrap();
    script.at_now(OPEN + 1);
    sim.fill_pending(&script, OPEN + 1);
    assert_eq!(sim.charges_paise(), Some(650));
}
