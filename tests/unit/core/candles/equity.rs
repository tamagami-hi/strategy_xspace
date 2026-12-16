use super::*;
use crate::candles::support::ohlc;
use crate::exchange::Exchange;
use time::macros::date;

const NSE: Exchange = Exchange::Nse;

fn stocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn an_equity_day_names_the_stocks_its_header_lists() {
    let listed = equity_stocks(&ohlc(), NSE, date!(2024 - 03 - 28)).unwrap();
    assert_eq!(listed, stocks(&["M&M", "RELIANCE", "TCS"]));
    let older = equity_stocks(&ohlc(), NSE, date!(2024 - 03 - 27)).unwrap();
    assert_eq!(older, stocks(&["M&M", "RELIANCE", "TCS"]));
}

#[test]
fn a_day_with_no_equity_file_is_an_error_not_an_empty_list() {
    let missing = equity_stocks(&ohlc(), NSE, date!(2024 - 03 - 29));
    assert!(missing.is_err(), "{missing:?}");
}

#[test]
fn a_day_not_yet_read_is_unread_for_every_stock() {
    let mut lists = EquityLists::default();
    let day = date!(2024 - 03 - 28);
    assert_eq!(lists.held(day, "M&M"), Held::Unread);
    assert!(!lists.is_read(day));
    lists.record(day, Ok(stocks(&["M&M", "TCS"])));
    assert!(lists.is_read(day));
    assert_eq!(lists.held(day, "M&M"), Held::Listed);
    assert_eq!(lists.held(day, "TCS"), Held::Listed);
    assert_eq!(lists.held(day, "ZYDUSLIFE"), Held::NotListed);
    assert_eq!(lists.held(date!(2024 - 03 - 27), "M&M"), Held::Unread);
}

#[test]
fn a_refused_header_leaves_its_day_unknown_with_the_reason() {
    let mut lists = EquityLists::default();
    let day = date!(2024 - 03 - 27);
    let refused = equity_stocks(&ohlc(), NSE, date!(2024 - 03 - 29)).unwrap_err();
    let reason = refused.to_string();
    lists.record(day, Err(refused.to_string()));
    assert!(lists.is_read(day));
    assert_eq!(lists.held(day, "M&M"), Held::Refused(reason.as_str()));
}

#[test]
fn a_stock_is_known_once_any_read_day_lists_it() {
    let mut lists = EquityLists::default();
    lists.record(date!(2024 - 03 - 27), Ok(stocks(&["M&M"])));
    lists.record(date!(2024 - 03 - 28), Ok(stocks(&["M&M", "TCS"])));
    assert!(lists.knows("TCS"));
    assert!(!lists.knows("INFY"));
    let all = lists.listed_where(|_| true);
    assert_eq!(all, stocks(&["M&M", "TCS"]));
    let early = lists.listed_where(|day| day == date!(2024 - 03 - 27));
    assert_eq!(early, stocks(&["M&M"]));
    assert!(lists.listed_where(|_| false).is_empty());
}

#[test]
fn many_stocks_on_many_days_each_answer_for_themselves() {
    let mut lists = EquityLists::default();
    let names: Vec<String> = (0..200).map(|n| format!("S{n:03}")).collect();
    let day = date!(2024 - 03 - 28);
    let evens: Vec<String> = names.iter().step_by(2).cloned().collect();
    lists.record(day, Ok(evens));
    lists.record(date!(2024 - 03 - 27), Ok(names.clone()));
    for (n, name) in names.iter().enumerate() {
        let expected = if n % 2 == 0 {
            Held::Listed
        } else {
            Held::NotListed
        };
        assert_eq!(lists.held(day, name), expected, "{name}");
    }
}
