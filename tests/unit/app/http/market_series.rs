use super::*;
use ssp_core::greeks::{Greeks, Unknown};

#[test]
fn depth_answers_its_levels_with_what_each_holds() {
    let level = Level {
        bid_price: Some(10_000),
        bid_qty: Some(75),
        bid_orders: Some(3),
        ask_price: None,
        ask_qty: None,
        ask_orders: None,
    };
    let shown = value_of(Some(&FeedValue::Depth(vec![level])));
    assert_eq!(shown[0]["bid_paise"], 10_000);
    assert_eq!(shown[0]["bid_qty"], 75);
    assert_eq!(shown[0]["bid_orders"], 3);
    assert_eq!(shown[0]["ask_paise"], Value::Null);
}

#[test]
fn a_time_past_any_calendar_is_refused_not_a_failure() {
    assert!(date_of_ms(u64::MAX).is_err());
    let refused = date_of_ms(u64::MAX).unwrap_err();
    assert_eq!(refused.status, axum::http::StatusCode::BAD_REQUEST);
    assert!(date_of_ms(1_793_000_000_000).is_ok());
}

#[test]
fn a_side_names_why_its_greeks_are_unknown_and_only_then() {
    let cell = |greeks| Cell {
        prices: Vec::new(),
        quantities: Vec::new(),
        greeks,
    };
    let key = InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").expect("a key");
    let unknown = side_view(&cell(Some(Err(Unknown::UnderIntrinsic))), Some(&key));
    assert_eq!(unknown["key"], "OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    assert_eq!(unknown["greeks_unknown"], "under_intrinsic");
    assert_eq!(unknown["delta"], Value::Null);
    assert_eq!(unknown["iv"], Value::Null);
    let greeks = Greeks {
        iv: 0.12,
        delta: 0.5,
        gamma: 0.0,
        theta: 0.0,
        vega: 0.0,
        rho: 0.0,
    };
    let known = side_view(&cell(Some(Ok(greeks))), Some(&key));
    assert_eq!(known["delta"], 0.5);
    assert_eq!(known["greeks_unknown"], Value::Null);
    let unasked = side_view(&cell(None), None);
    assert_eq!(unasked["greeks_unknown"], Value::Null);
    assert_eq!(unasked["key"], Value::Null);
}
