use super::{SpanParts, elm, span_parts};
use crate::margin::book::{Book, netted};
use crate::margin::support::{ATM, LOT, NEXT_WEEKLY, WEEKLY, elm_day, nifty};
use crate::span::elm::ElmDay;
use crate::span::support::{CONTRACT_ELM, call, elm_of, put};
use time::macros::date;

fn calendar() -> Book {
    netted([(call(WEEKLY, ATM), -LOT), (call(NEXT_WEEKLY, ATM), LOT)])
}

#[test]
fn the_day_before_an_expiry_the_book_is_one_and_its_calendar_is_charged() {
    let parts = span_parts(&nifty(), &calendar(), date!(2026 - 11 - 06)).unwrap();
    let matched_micro = 65 * 505_000i64;
    let expected = SpanParts {
        scan: 65 * 7_000,
        calendar: matched_micro * 42_400 / 1_000_000,
        nov: 65 * (26_000 - 20_000),
    };
    assert_eq!(expected.calendar, 1_391_780);
    assert_eq!(parts, expected);
    assert_eq!(parts.margin(), Some(1_456_780));
}

#[test]
fn on_an_expiry_day_the_expiring_contracts_are_scanned_apart_and_no_spread_crosses() {
    let parts = span_parts(&nifty(), &calendar(), WEEKLY).unwrap();
    let expected = SpanParts {
        scan: 65 * 220_000 + 65 * 26_000,
        calendar: 0,
        nov: 65 * (26_000 - 20_000),
    };
    assert_eq!(parts, expected);
    assert_eq!(parts.margin(), Some(15_600_000));
}

#[test]
fn the_expiring_contracts_still_net_among_themselves() {
    let book = netted([(call(WEEKLY, ATM), -LOT), (put(WEEKLY, ATM), -LOT)]);
    let before = span_parts(&nifty(), &book, date!(2026 - 11 - 06)).unwrap();
    assert_eq!(span_parts(&nifty(), &book, WEEKLY).unwrap(), before);
    assert_eq!(before.scan, 65 * (221_000 - 20_000));
}

#[test]
fn the_expiry_day_s_2_percent_is_the_file_s_own_rate_and_nothing_is_added() {
    let file = CONTRACT_ELM
        .replace("09-NOV-2026,24000,CE,0,2", "09-NOV-2026,24000,CE,0,4")
        .replace("09-NOV-2026,24000,PE,0,2", "09-NOV-2026,24000,PE,0,4");
    let expiry = elm_of(Some(&file), None, &["NIFTY"]).unwrap();
    let before = elm_day();
    let commodity = nifty();
    let charged = |day: &ElmDay, book: &Book| {
        elm(&commodity, book, |contract| day.rate_ppm("NIFTY", contract)).unwrap()
    };
    let book = calendar();
    assert_eq!(charged(&before, &book), 65 * 2_400_000 / 50);
    assert_eq!(charged(&expiry, &book), 65 * 2_400_000 / 25);
    let both = netted([(call(WEEKLY, ATM), -LOT), (call(NEXT_WEEKLY, ATM), -LOT)]);
    assert_eq!(
        charged(&expiry, &both),
        65 * 2_400_000 / 25 + 65 * 2_400_000 / 50
    );
}
