use crate::span::elm::ElmDay;
use crate::span::support::{CONTRACT_ELM, STOCK_ELM, call, elm_of, future, put};
use time::macros::date;

fn both() -> ElmDay {
    elm_of(Some(CONTRACT_ELM), Some(STOCK_ELM), &["NIFTY", "M&M"]).unwrap()
}

#[test]
fn every_contract_s_own_rate_is_read_in_parts_per_million() {
    let elm = both();
    let november = date!(2026 - 11 - 23);
    assert_eq!(
        elm.rate_ppm("NIFTY", &call(november, 2_400_000)),
        Some(20_000)
    );
    assert_eq!(
        elm.rate_ppm("NIFTY", &call(november, 2_550_000)),
        Some(30_000)
    );
    assert_eq!(
        elm.rate_ppm("NIFTY", &put(november, 2_250_000)),
        Some(30_000)
    );
    assert_eq!(elm.rate_ppm("NIFTY", &future(november)), Some(20_000));
    assert_eq!(elm.rate_ppm("M&M", &future(november)), Some(52_500));
    assert_eq!(elm.rate_ppm("M&M", &put(november, 361_250)), Some(70_000));
}

#[test]
fn a_contract_with_no_row_has_no_rate_and_takes_no_other_s() {
    let elm = both();
    let november = date!(2026 - 11 - 23);
    assert_eq!(elm.rate_ppm("NIFTY", &call(november, 2_405_000)), None);
    assert_eq!(
        elm.rate_ppm("NIFTY", &put(date!(2026 - 11 - 17), 2_400_000)),
        None
    );
    assert_eq!(elm.rate_ppm("M&M", &future(date!(2026 - 12 - 29))), None);
    assert_eq!(elm.rate_ppm("BANKNIFTY", &call(november, 2_400_000)), None);
}

#[test]
fn only_the_underlyings_asked_for_are_read() {
    let elm = elm_of(Some(CONTRACT_ELM), Some(STOCK_ELM), &["NIFTY"]).unwrap();
    let november = date!(2026 - 11 - 23);
    assert_eq!(elm.rate_ppm("NIFTY", &future(november)), Some(20_000));
    assert_eq!(elm.rate_ppm("M&M", &future(november)), None);
}

#[test]
fn without_the_contract_file_a_stock_s_future_takes_its_stock_s_rate_and_nothing_else_does() {
    let elm = elm_of(None, Some(STOCK_ELM), &["NIFTY", "M&M", "SBIN"]).unwrap();
    let november = date!(2026 - 11 - 23);
    assert_eq!(elm.rate_ppm("M&M", &future(november)), Some(52_500));
    assert_eq!(elm.rate_ppm("SBIN", &future(november)), Some(35_000));
    assert_eq!(elm.rate_ppm("M&M", &call(november, 360_000)), None);
    assert_eq!(elm.rate_ppm("NIFTY", &future(november)), None);
}

#[test]
fn with_neither_file_no_contract_has_a_rate() {
    let elm = elm_of(None, None, &["M&M"]).unwrap();
    assert_eq!(elm.rate_ppm("M&M", &future(date!(2026 - 11 - 23))), None);
}
