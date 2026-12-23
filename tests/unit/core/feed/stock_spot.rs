use super::*;
use time::macros::date;

fn stocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_stocks_spot_on_a_day_says_known_or_why_not_in_the_dashboards_words() {
    let mut lists = EquityLists::default();
    lists.record(date!(2024 - 03 - 27), Ok(stocks(&["TCS"])));
    lists.record(date!(2024 - 03 - 28), Err("torn".to_string()));
    let at = |file, name, day| {
        let spot = StockSpot::of(&lists, file, name, day);
        (spot.shown(), spot.unknown())
    };
    assert_eq!(at(true, "TCS", date!(2024 - 03 - 27)), (Some(true), None));
    assert_eq!(
        at(true, "M&M", date!(2024 - 03 - 27)),
        (Some(false), Some("no_cash_candle"))
    );
    assert_eq!(
        at(false, "TCS", date!(2024 - 03 - 27)),
        (Some(false), Some("no_cash_candle"))
    );
    assert_eq!(
        at(true, "TCS", date!(2024 - 03 - 28)),
        (None, Some("refused"))
    );
    assert_eq!(
        at(true, "TCS", date!(2024 - 03 - 29)),
        (None, Some("unread"))
    );
}
