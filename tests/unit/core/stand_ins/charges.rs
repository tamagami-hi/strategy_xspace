use super::*;
use crate::stand_ins::StandIns;
use time::macros::date;

const FIRST: Date = date!(2024 - 10 - 01);
const LATER: Date = date!(2026 - 04 - 01);
const DAY: Date = date!(2019 - 02 - 15);

fn row(id: i64, side: ChargeSide, effective_from: Date) -> ChargeRow {
    ChargeRow {
        id,
        exchange: Exchange::Nse,
        instrument_kind: InstrumentKind::IndexOption,
        component: ChargeComponent::Stt,
        side,
        basis: ChargeBasis::PremiumTurnover,
        rate_ppb: 1_000_000 * id,
        applies_to: None,
        effective_from,
        verified: true,
    }
}

fn nearest(rows: &[ChargeRow], side: ChargeSide, date: Date) -> Option<i64> {
    nearest_charge(rows, side, date).map(|row| row.id)
}

#[test]
fn the_earliest_rate_of_the_side_is_the_nearest_to_an_older_day() {
    let rows = [
        row(1, ChargeSide::Sell, LATER),
        row(2, ChargeSide::Sell, FIRST),
        row(3, ChargeSide::Buy, date!(2023 - 01 - 01)),
    ];
    assert_eq!(nearest(&rows, ChargeSide::Sell, DAY), Some(2));
    assert_eq!(nearest(&rows, ChargeSide::Buy, DAY), Some(3));
    assert_eq!(nearest(&rows, ChargeSide::Both, DAY), None);
    assert_eq!(nearest(&[], ChargeSide::Sell, DAY), None);
}

#[test]
fn a_day_on_or_after_the_first_rate_has_no_stand_in() {
    let rows = [
        row(1, ChargeSide::Sell, LATER),
        row(2, ChargeSide::Sell, FIRST),
    ];
    assert_eq!(nearest(&rows, ChargeSide::Sell, FIRST), None);
    let tied = [
        row(1, ChargeSide::Sell, FIRST),
        row(2, ChargeSide::Sell, FIRST),
    ];
    assert_eq!(nearest(&tied, ChargeSide::Sell, FIRST), None);
}

#[test]
fn two_first_rates_of_one_date_or_of_overlapping_sides_are_never_chosen_between() {
    let tied = [
        row(1, ChargeSide::Sell, FIRST),
        row(2, ChargeSide::Sell, FIRST),
    ];
    assert_eq!(nearest(&tied, ChargeSide::Sell, DAY), None);
    let mixed = [
        row(1, ChargeSide::Both, date!(2018 - 01 - 01)),
        row(2, ChargeSide::Sell, FIRST),
    ];
    assert_eq!(nearest(&mixed, ChargeSide::Sell, DAY), None);
    assert_eq!(
        nearest(&mixed, ChargeSide::Both, date!(2017 - 01 - 02)),
        None
    );
}

fn stood(rows: &[ChargeRow]) -> StandIns {
    let traded = (Exchange::Nse, InstrumentKind::IndexOption);
    let days = [DAY, date!(2019 - 02 - 18)].into_iter();
    let (charges, bare) = stood_in_charges(rows, traded, DAY, days);
    assert_eq!(bare, []);
    StandIns {
        charges,
        ..StandIns::default()
    }
}

#[test]
fn a_rate_entered_since_that_is_in_force_on_the_day_keeps_the_stand_in_out() {
    let sell = ChargeSide::Sell;
    let known = row(2, sell, FIRST);
    let stand_ins = stood(std::slice::from_ref(&known));
    let in_force = |rows: &[ChargeRow]| {
        let (exchange, kind) = (known.exchange, known.instrument_kind);
        let own = charge_in_force(rows, exchange, kind, known.component, sell, DAY);
        own.map(|row| row.id)
    };
    let copied = stand_ins.charge_rows(std::slice::from_ref(&known));
    assert_eq!((copied.len(), in_force(&copied)), (2, Some(2)));
    assert_eq!(stand_ins.used(&[], &copied), stand_ins);
    for (side, first) in [
        (sell, date!(2018 - 01 - 01)),
        (sell, DAY),
        (ChargeSide::Both, DAY),
    ] {
        let entered = [known.clone(), row(3, side, first)];
        let all = stand_ins.charge_rows(&entered);
        assert_eq!(all, entered, "{first}");
        assert!(stand_ins.used(&[], &all).is_empty(), "{first}");
    }
    let moved = [row(2, sell, DAY)];
    let all = stand_ins.charge_rows(&moved);
    assert_eq!((all.len(), in_force(&all)), (1, Some(2)));
    assert!(stand_ins.used(&[], &all).is_empty());
    let settles = ChargeRow {
        basis: ChargeBasis::SettlementValue,
        ..row(4, sell, DAY)
    };
    let bought = row(5, ChargeSide::Buy, DAY);
    let others = [known.clone(), settles, bought];
    assert_eq!(stand_ins.charge_rows(&others).len(), 4);
}
