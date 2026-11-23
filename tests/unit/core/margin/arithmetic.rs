use super::{SpanParts, Uncharged, elm, span_parts};
use crate::margin::book::{Book, netted};
use crate::margin::support::{
    ATM, LOT, MONTHLY, NEXT_MONTHLY, NEXT_WEEKLY, WEEKLY, elm_day, futures_calendar, iron_condor,
    nifty, short_straddle,
};
use crate::span::support::{BEGIN_OF_DAY, DAY, call, future, put, read};
use crate::span::table::Contract;

fn parts(book: &Book) -> SpanParts {
    span_parts(&nifty(), book, DAY).unwrap()
}

fn charged(book: &Book) -> i64 {
    let day = elm_day();
    elm(&nifty(), book, |contract| day.rate_ppm("NIFTY", contract)).unwrap()
}

fn of(scan: i64, calendar: i64, nov: i64) -> SpanParts {
    SpanParts {
        scan,
        calendar,
        nov,
    }
}

#[test]
fn a_short_call_s_span_is_its_worst_scenario_raised_by_its_own_price() {
    let book = netted([(call(MONTHLY, ATM), -LOT)]);
    let parts = parts(&book);
    assert_eq!(parts, of(65 * 210_000, 0, -65 * 30_000));
    assert_eq!(parts.margin(), Some(15_600_000));
    assert_eq!(charged(&book), 65 * 2_400_000 / 50);
}

#[test]
fn a_long_call_needs_only_its_premium_and_bears_no_elm() {
    let book = netted([(call(MONTHLY, ATM), LOT)]);
    let parts = parts(&book);
    assert_eq!(parts, of(65 * 29_900, 0, 65 * 30_000));
    assert_eq!(parts.margin(), Some(0));
    assert_eq!(charged(&book), 0);
}

#[test]
fn a_short_straddle_is_the_worst_sum_and_never_the_sum_of_the_worst() {
    let book = netted(short_straddle());
    let parts = parts(&book);
    assert_eq!(parts, of(65 * 186_100, 0, -65 * 54_000));
    assert_eq!(parts.margin(), Some(15_606_500));
    assert_eq!(charged(&book), 2 * 3_120_000);
}

#[test]
fn an_iron_condor_is_far_below_the_sum_of_its_legs_and_its_elm_is_unchanged() {
    let book = iron_condor();
    let condor = parts(&book);
    assert_eq!(condor, of(65 * 89_000, 0, -65 * 49_500));
    assert_eq!(condor.margin(), Some(9_002_500));
    let alone: i64 = book
        .iter()
        .map(|(contract, quantity)| parts(&netted([(*contract, *quantity)])).margin().unwrap())
        .sum();
    assert_eq!(alone, 15_600_000 + 65 * (206_000 + 24_000));
    assert_eq!(charged(&book), charged(&netted(short_straddle())));
}

#[test]
fn a_futures_calendar_is_charged_on_the_matched_delta_and_its_elm_on_both_legs() {
    let book = futures_calendar();
    let parts = parts(&book);
    assert_eq!(parts, of(65 * 2_200, 65 * 43_600, 0));
    assert_eq!(parts.margin(), Some(2_977_000));
    assert_eq!(charged(&book), 65 * (2_406_000 + 2_420_000) / 50);
}

#[test]
fn an_option_calendar_is_matched_by_composite_delta_and_rounded_up_to_a_paisa() {
    let book = netted([(call(WEEKLY, ATM), -LOT), (call(NEXT_WEEKLY, ATM), 2 * LOT)]);
    let matched_micro = 65 * 512_300i64;
    assert_eq!(matched_micro * 42_400, 1_411_898_800_000);
    assert_eq!(parts(&book).calendar, 1_411_899);
}

#[test]
fn spreads_form_in_the_file_s_priority_order_and_use_each_delta_once() {
    let book = netted([
        (call(WEEKLY, ATM), -2 * LOT),
        (call(NEXT_WEEKLY, ATM), LOT),
        (future(NEXT_MONTHLY), LOT),
    ]);
    let first = 65 * 505_000i64;
    let second = 2 * 65 * 512_300 - first;
    let expected = first * 42_400 + second * 43_000;
    assert_eq!(expected, 2_844_062_000_000);
    assert_eq!(parts(&book).calendar, 2_844_062);
}

#[test]
fn legs_on_the_same_side_of_the_delta_form_no_spread() {
    let book = netted([
        (call(WEEKLY, ATM), -LOT),
        (call(NEXT_WEEKLY, ATM), -LOT),
        (put(MONTHLY, ATM), LOT),
    ]);
    assert_eq!(parts(&book).calendar, 0);
}

#[test]
fn a_tie_between_scenarios_is_counted_once() {
    let book = netted([(future(MONTHLY), LOT)]);
    assert_eq!(parts(&book), of(65 * 241_000, 0, 0));
}

#[test]
fn a_contract_held_both_ways_is_held_net() {
    let flat = netted([(call(MONTHLY, ATM), LOT), (call(MONTHLY, ATM), -LOT)]);
    assert!(flat.is_empty());
    assert_eq!(parts(&flat), of(0, 0, 0));
    let book = netted([
        (call(MONTHLY, ATM), 2 * LOT),
        (call(MONTHLY, ATM), -3 * LOT),
    ]);
    assert_eq!(parts(&book).margin(), Some(15_600_000));
    assert_eq!(charged(&book), 3_120_000);
}

#[test]
fn elm_is_rounded_up_to_a_paisa_against_the_trader() {
    let stock = read(BEGIN_OF_DAY)
        .unwrap()
        .commodities
        .remove("M&M")
        .unwrap();
    let day = elm_day();
    let one = netted([(future(MONTHLY), 1)]);
    let rate = |contract: &Contract| day.rate_ppm("M&M", contract);
    assert_eq!(361_235 * 52_500, 18_964_837_500i64);
    assert_eq!(elm(&stock, &one, rate), Ok(18_965));
    let short = netted([(future(MONTHLY), -1)]);
    assert_eq!(elm(&stock, &short, rate), Ok(18_965));
}

#[test]
fn a_contract_the_file_does_not_hold_is_named_and_never_a_nearby_one() {
    let contract = call(MONTHLY, 2_405_000);
    let book = netted([(contract, -LOT)]);
    let missing = Err(Uncharged::Missing(contract));
    assert_eq!(span_parts(&nifty(), &book, DAY), missing);
    let contract = future(WEEKLY);
    let book = netted([(contract, LOT)]);
    let missing = Err(Uncharged::Missing(contract));
    assert_eq!(elm(&nifty(), &book, |_| Some(20_000)), missing);
}

#[test]
fn a_contract_with_no_rate_is_named_and_a_long_option_needs_none() {
    let short = call(MONTHLY, ATM);
    let book = netted([(short, -LOT), (put(MONTHLY, ATM), LOT)]);
    let none = |_: &Contract| None;
    assert_eq!(elm(&nifty(), &book, none), Err(Uncharged::NoRate(short)));
    let book = netted([(put(MONTHLY, ATM), LOT)]);
    assert_eq!(elm(&nifty(), &book, none), Ok(0));
}

#[test]
fn an_amount_past_what_paise_hold_is_never_wrapped() {
    let book = netted([(call(MONTHLY, ATM), i64::MIN + 1)]);
    assert_eq!(span_parts(&nifty(), &book, DAY), Err(Uncharged::TooLarge));
    assert_eq!(elm(&nifty(), &book, |_| Some(1)), Err(Uncharged::TooLarge));
    assert_eq!(of(i64::MAX, 1, 0).margin(), None);
}
