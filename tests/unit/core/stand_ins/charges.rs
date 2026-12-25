use super::*;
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
