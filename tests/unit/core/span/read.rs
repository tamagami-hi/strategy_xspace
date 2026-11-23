use crate::span::name::Kind;
use crate::span::read::read_span;
use crate::span::support::{BEGIN_OF_DAY, DAY, call, edited, future, name_of, put, read};
use crate::span::table::Spread;
use time::macros::{date, datetime};

#[test]
fn a_future_s_price_array_and_delta_are_read_exactly() {
    let table = read(BEGIN_OF_DAY).unwrap();
    assert_eq!(table.created, datetime!(2026-11-03 22:25));
    let nifty = &table.commodities["NIFTY"];
    assert_eq!(nifty.price, 2_400_000);
    let risk = nifty.risk(&future(date!(2026 - 11 - 23))).unwrap();
    assert_eq!((risk.price, risk.delta_micro), (2_406_000, 1_000_000));
    assert_eq!(
        risk.losses,
        [
            1_000, 1_000, -79_000, -79_000, 81_000, 81_000, -159_000, -159_000, 161_000, 161_000,
            -239_000, -239_000, 241_000, 241_000, -167_650, 168_350,
        ]
    );
}

#[test]
fn an_option_s_composite_delta_is_read_and_never_its_own_delta() {
    let table = read(BEGIN_OF_DAY).unwrap();
    let nifty = &table.commodities["NIFTY"];
    let risk = nifty.risk(&call(date!(2026 - 11 - 09), 2_400_000)).unwrap();
    assert_eq!((risk.price, risk.delta_micro), (20_000, 512_300));
    assert_eq!(risk.losses[10], -220_000);
    let risk = nifty.risk(&put(date!(2026 - 11 - 09), 2_400_000)).unwrap();
    assert_eq!((risk.price, risk.delta_micro), (19_000, -487_700));
    assert_eq!(risk.losses[15], -161_350);
}

#[test]
fn a_contract_the_file_does_not_hold_is_not_found_by_a_nearby_one() {
    let table = read(BEGIN_OF_DAY).unwrap();
    let nifty = &table.commodities["NIFTY"];
    let expiry = date!(2026 - 11 - 23);
    assert!(nifty.risk(&call(expiry, 2_400_000)).is_some());
    assert_eq!(nifty.risk(&call(expiry, 2_405_000)), None);
    assert_eq!(nifty.risk(&put(date!(2026 - 11 - 17), 2_400_000)), None);
    assert_eq!(nifty.risk(&future(date!(2026 - 11 - 09))), None);
}

#[test]
fn spreads_are_held_in_the_file_s_priority_order() {
    let table = read(BEGIN_OF_DAY).unwrap();
    let spread = |near, far, rate| Spread { near, far, rate };
    assert_eq!(
        table.commodities["NIFTY"].spreads,
        [
            spread(date!(2026 - 11 - 09), date!(2026 - 11 - 17), 42_400),
            spread(date!(2026 - 11 - 09), date!(2026 - 12 - 29), 43_000),
            spread(date!(2026 - 11 - 17), date!(2026 - 11 - 23), 42_400),
            spread(date!(2026 - 11 - 23), date!(2026 - 12 - 29), 43_600),
        ]
    );
}

#[test]
fn an_escaped_symbol_is_read_as_it_is_traded() {
    let table = read(BEGIN_OF_DAY).unwrap();
    assert_eq!(
        table.commodities.keys().collect::<Vec<_>>(),
        ["M&M", "NIFTY"]
    );
    let stock = &table.commodities["M&M"];
    assert_eq!(stock.price, 360_045);
    let risk = stock.risk(&future(date!(2026 - 11 - 23))).unwrap();
    assert_eq!((risk.price, risk.losses[14]), (361_235, -41_948));
}

#[test]
fn an_end_of_day_file_is_read_under_its_own_name() {
    let text = edited("<isSetl>0</isSetl>", "<isSetl>1</isSetl>");
    let table = read_span(text.as_bytes(), name_of(DAY, Kind::EndOfDay)).unwrap();
    assert_eq!(table.commodities.len(), 2);
}

#[test]
fn on_an_expiry_day_the_file_s_own_scan_tiers_set_the_day_apart() {
    let one =
        "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let two = "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261109</ePe></tier><tier><tn>2</tn><sPe>20261117</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let text = edited(one, two).replace("<date>20261104</date>", "<date>20261109</date>");
    let named = name_of(date!(2026 - 11 - 09), Kind::BeginOfDay);
    let table = read_span(text.as_bytes(), named).unwrap();
    assert!(
        table.commodities["NIFTY"]
            .risk(&future(date!(2026 - 11 - 23)))
            .is_some()
    );
}

#[test]
fn an_underlying_whose_last_contracts_expire_on_the_day_has_one_tier() {
    let text = BEGIN_OF_DAY.replace("<date>20261104</date>", "<date>20261123</date>");
    let start = text.find("<series><pe>20261109").unwrap();
    let end = text.find("<series><pe>20261123").unwrap();
    let nifty =
        "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let apart = "<scanTiers><tier><tn>1</tn><sPe>20261123</sPe><ePe>20261123</ePe></tier><tier><tn>2</tn><sPe>20261229</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let text = format!("{}{}", &text[..start], &text[end..]).replace(nifty, apart);
    let named = name_of(date!(2026 - 11 - 23), Kind::BeginOfDay);
    let table = read_span(text.as_bytes(), named).unwrap();
    assert_eq!(table.commodities["M&M"].contracts.len(), 1);
}
