use super::*;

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
