use super::*;
use crate::db::job_list::ListOrder;
use crate::http::filters::{DayAsked, TradeAsked, day_filter, sort_of, trade_filter};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::catalogue::sources::{
    MINUTES, SECONDS, StockMinutes, with_minutes, with_stock_minutes,
};
use ssp_core::feed::candles::CandleFrame;
use ssp_core::feed::instruments::kind_named;
use ssp_core::results::settings::DayOfWeek;

const TABLES: &str = include_str!("../../../../migrations/0001_init.sql");

fn trade_asked<'a>(name: &str, word: &'a str) -> TradeAsked<'a> {
    let given = |asked: &str| (asked == name).then_some(word);
    TradeAsked {
        days: DayAsked::default(),
        side: given("side"),
        leg: None,
        exit_reason: given("exit_reason"),
        result: given("result"),
    }
}

#[test]
fn the_statuses_are_those_the_tables_hold() {
    for statuses in [&RUN_STATUSES[..], &JOB_STATUSES[..]] {
        let quoted: Vec<String> = statuses.iter().map(|word| format!("'{word}'")).collect();
        let check = format!("check (status in ({}))", quoted.join(", "));
        assert!(TABLES.contains(&check), "{check}");
    }
}

#[test]
fn every_word_offered_is_one_the_routes_read() {
    let mut problems = Vec::new();
    for (name, words) in [
        ("side", SIDES.to_vec()),
        ("exit_reason", exit_reasons()),
        ("result", RESULTS.to_vec()),
    ] {
        for word in words {
            trade_filter(&trade_asked(name, word), &mut problems);
        }
    }
    for sort in TRADE_SORTS {
        for order in DIRECTIONS {
            sort_of(Some(sort), Some(order), &mut problems);
        }
    }
    let every_day = WEEKDAYS.join(",");
    let asked = DayAsked {
        weekday: Some(&every_day),
        ..DayAsked::default()
    };
    day_filter(&asked, &mut problems);
    assert_eq!(problems, []);
    for timeframe in TIMEFRAMES {
        assert!(CandleFrame::parse(timeframe).is_ok(), "{timeframe}");
    }
    for kind in instrument_kinds() {
        assert!(kind_named(kind).is_ok(), "{kind}");
    }
}

#[test]
fn the_weekdays_kinds_and_sources_are_all_the_code_has_and_each_job_order_is_one_it_reads() {
    assert_eq!(WEEKDAYS, DayOfWeek::ALL.map(DayOfWeek::name));
    assert_eq!(SOURCES, [SECONDS, MINUTES]);
    let mut catalogue = Catalogue {
        as_of_ts: 0,
        range: None,
        include_untrusted_days: false,
        underlyings: Vec::new(),
    };
    with_minutes(&mut catalogue, &["NIFTY".to_string()]);
    let stock = StockMinutes {
        name: "RELIANCE".to_string(),
        derivatives: Vec::new(),
    };
    with_stock_minutes(&mut catalogue, &[stock]);
    let kinds: Vec<&str> = catalogue
        .underlyings
        .iter()
        .map(|entry| entry.kind)
        .collect();
    assert_eq!(kinds, UNDERLYING_KINDS);
    for order in JOB_ORDERS {
        let read = serde_json::from_value::<ListOrder>(order.into());
        assert!(read.is_ok(), "{order}");
    }
}

#[test]
fn a_word_or_one_of_several_that_is_not_offered_is_refused_naming_those_that_are() {
    assert_eq!(one_of("side", None, &SIDES), Ok(()));
    assert_eq!(one_of("side", Some("buy"), &SIDES), Ok(()));
    let refused = one_of("side", Some("long"), &SIDES).unwrap_err();
    let named = ToolError::BadArguments("side is one of buy, sell".to_string());
    assert_eq!(refused, named);
    assert_eq!(each_of("weekday", Some("mon, thu"), &WEEKDAYS), Ok(()));
    assert_eq!(each_of("weekday", None, &WEEKDAYS), Ok(()));
    assert!(each_of("weekday", Some("mon,monday"), &WEEKDAYS).is_err());
    assert!(each_of("weekday", Some(""), &WEEKDAYS).is_err());
}
