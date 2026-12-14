use crate::backtest::support::sessions;
use crate::exchange::Exchange;
use crate::margin::day::MarginDay;
use crate::margin::store::{
    Store, days, exchange_of, held, of_underlying, read_day, reasons, spans,
};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::margin::walk::{Given, margin_days};
use crate::results::trades::Trade;
use crate::span::name::Kind;
use crate::span::support::{BEGIN_OF_DAY, CONTRACT_ELM, DAY, call};
use crate::tables::HolidayRow;
use std::sync::atomic::AtomicBool;
use time::Date;
use time::macros::{date, time};

const NIFTY: &str = "NIFTY";
const SENSEX: &str = "SENSEX";
const BANKEX: &str = "BANKEX";
const UNCLASSIFIED: &str = "SENSEX50";
const THURSDAY: Date = date!(2026 - 11 - 05);
const FRIDAY: Date = date!(2026 - 11 - 06);
const MONDAY: Date = date!(2026 - 11 - 09);
const SPAN: i64 = 15_600_000;
const ELM: i64 = 3_120_000;

fn short(symbol: &str, date: Date) -> Vec<Trade> {
    let exit = Some((date, time!(12:00), 30_000));
    let entry = (date, time!(09:20), 30_000);
    let trade = held(1, call(MONTHLY, ATM), -LOT, entry, exit);
    vec![of_underlying(trade, symbol)]
}

fn begin_of_day(symbol: &str) -> Store {
    let store = Store::new();
    let (created, zipped) = ("202611032225", "2026-11-03T22:26");
    let text = BEGIN_OF_DAY.replace(NIFTY, symbol);
    store.span_of(DAY, Kind::BeginOfDay, created, zipped, &text);
    store.contract_elm(DAY, &CONTRACT_ELM.replace(NIFTY, symbol));
    store
}

#[test]
fn a_bse_index_s_book_takes_nse_clearing_s_figure_as_a_nifty_one_does() {
    for (symbol, exchange) in [
        (NIFTY, Exchange::Nse),
        (SENSEX, Exchange::Bse),
        (BANKEX, Exchange::Bse),
    ] {
        let trades = short(symbol, DAY);
        assert_eq!(exchange_of(&trades), exchange);
        let day = read_day(&begin_of_day(symbol), &trades, DAY);
        let parts = [day.span, day.elm, day.premium, day.m_t];
        assert_eq!(parts, [SPAN, ELM, 0, SPAN + ELM].map(Some), "{symbol}");
        assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
    }
}

#[test]
fn an_option_on_a_name_no_index_row_holds_is_margined_as_an_nse_stock_s() {
    let store = begin_of_day(UNCLASSIFIED);
    let trades = short(UNCLASSIFIED, DAY);
    assert_eq!(exchange_of(&trades), Exchange::Nse);
    let day = read_day(&store, &trades, DAY);
    assert!(reasons(&day).is_empty(), "{:?}", reasons(&day));
    let parts = [day.span, day.elm, day.premium, day.m_t];
    assert_eq!(parts, [SPAN, ELM, 0, SPAN + ELM].map(Some));
    assert_eq!(spans(&day), ["nsccl.20261104.i1"]);
}

#[test]
fn a_sensex_contract_that_nse_s_file_does_not_hold_is_named() {
    let day = read_day(&begin_of_day(NIFTY), &short(SENSEX, DAY), DAY);
    assert_eq!(
        reasons(&day),
        ["contract_missing: SENSEX 2026-11-23 24000 CE is not in nsccl.20261104.i1"]
    );
}

#[test]
fn a_sensex_day_with_no_file_is_still_unknown() {
    let day = read_day(&begin_of_day(SENSEX), &short(SENSEX, THURSDAY), THURSDAY);
    assert_eq!(
        reasons(&day),
        ["no_file: no SPAN file was in force for SENSEX"]
    );
}

fn on_monday(store: &Store, holiday: Exchange) -> MarginDay {
    let holidays = [HolidayRow {
        date: FRIDAY,
        exchange: holiday,
    }];
    let given = Given {
        trades: &short(SENSEX, MONDAY),
        days: &days(&[MONDAY]),
        exchange: Exchange::Bse,
        sessions: &sessions(),
        holidays: &holidays,
        folder: &store.folder(),
    };
    let walked = margin_days(&given, &mut |_, _| {}, &AtomicBool::new(false));
    walked.unwrap().days.remove(0)
}

#[test]
fn a_sensex_book_s_stand_in_follows_nse_clearing_s_days() {
    let store = Store::new();
    let (created, zipped) = ("202611051700", "2026-11-05T17:00");
    let text = BEGIN_OF_DAY.replace(NIFTY, SENSEX);
    store.span_of(THURSDAY, Kind::EndOfDay, created, zipped, &text);
    store.contract_elm(MONDAY, &CONTRACT_ELM.replace(NIFTY, SENSEX));
    let day = on_monday(&store, Exchange::Nse);
    assert_eq!((day.m_t, day.prior_eod), (Some(SPAN + ELM), true));
    assert_eq!(spans(&day), ["nsccl.20261105.s"]);
    let day = on_monday(&store, Exchange::Bse);
    assert_eq!((day.m_t, day.prior_eod), (None, false));
}
