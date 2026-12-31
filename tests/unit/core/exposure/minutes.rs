use super::support::{
    Leg, Quote, STRIKE, frame, hand_trade, hand_view, ms, parts_sum, rates, row_on, view_day,
    write_day,
};
use crate::archive::chain::columns::Side as ChainSide;
use crate::backtest::support::sessions;
use crate::candles::support::candle_fixtures;
use crate::exposure::attribution::{Attributed, Attribution, Given, NO_MARKET_DATA, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::holding::Contract;
use crate::exposure::minutes::{Mixed, NO_CANDLE_FOLDER, NO_MINUTE_FILE, NOT_IN_CHAIN_FILE};
use crate::exposure::read::{ReadBasis, pricing_at, read_contract};
use crate::exposure::rows::ATTRIBUTION_FILE;
use crate::exposure::step::ViewPart;
use crate::exposure::stored::{MINUTES_IV, StoredView, write_attribution};
use crate::exposure::walk::walk;
use crate::greeks::black76;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewDay;
use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::view::View;
use crate::whatif::expiry_afternoon::{self, DAY, DEEP, LEVEL};
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
use time::{Date, Time};

const MONDAY: Date = date!(2026 - 07 - 27);
const FRIDAY: Date = date!(2026 - 07 - 24);
const EXPIRY: Date = date!(2026 - 07 - 28);
const ATM_CLOSE: i64 = 8_000;
const GROSS: i64 = -65 * (8_005 - 7_995);

fn run_week() -> PathBuf {
    candle_fixtures().join("RUN")
}

fn coarse_week() -> PathBuf {
    candle_fixtures().join("RUN_5M")
}

fn sold_call(date: Date, entry: Time, exit: Time) -> Trade {
    let leg = Leg {
        id: 1,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry: EXPIRY,
        entry: (ms(date, entry), 7_995),
        exit: Some((ms(date, exit), 8_005)),
    };
    hand_trade(&leg, date)
}

fn minute_day(date: Date, gross: Option<i64>) -> ViewDay {
    let mut day = view_day(date, gross);
    day.day.data_source = Some(DataSource::Candles);
    day
}

fn monday_view(trade: Trade) -> StoredView {
    hand_view(vec![trade], vec![minute_day(MONDAY, Some(GROSS))])
}

fn attribute(
    archive: &Path,
    candles: Option<&Path>,
    stored: &StoredView,
) -> (Attributed, Vec<Date>) {
    attribute_on(archive, candles, stored, (&rates(), &sessions()))
}

fn attribute_on(
    archive: &Path,
    candles: Option<&Path>,
    stored: &StoredView,
    (rates, sessions): (&[RiskFreeRateRow], &[SessionRow]),
) -> (Attributed, Vec<Date>) {
    let mut part = Attribution::new(Given {
        view: "base",
        holdings: stored.holdings(),
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates,
            sessions,
            step_seconds: STEP_SECONDS,
            time: None,
        },
        candle_folder: candles.is_some(),
    });
    let opened = part.dates();
    let source = Mixed {
        seconds: stored.sources(archive),
        minutes: candles.map(|root| stored.minute_days(root)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened.clone(), &mut part, &mut |_, _| {}, &stop).unwrap();
    (part.finish(), opened)
}

#[test]
fn a_candle_day_is_read_from_the_1min_chain_and_its_parts_add_to_its_gross() {
    let empty = tempfile::tempdir().unwrap();
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let (attributed, opened) = attribute(empty.path(), Some(&run_week()), &stored);
    assert_eq!(opened, vec![MONDAY]);
    let row = row_on(&attributed, MONDAY);
    assert_eq!(row.unknown, None);
    assert_ne!(row.unknown.as_deref(), Some(NO_MARKET_DATA));
    assert!(row.reads > 2, "{row:?}");
    assert_eq!(parts_sum(row) + row.residual.unwrap(), GROSS);
    assert_eq!(
        row.execution,
        Some(-65 * (ATM_CLOSE - 7_995) - 65 * (8_005 - ATM_CLOSE))
    );
}

#[test]
fn a_minute_read_takes_the_strikes_close_and_our_own_iv_never_the_one_fyers_saved() {
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let day = Arc::new(stored.minute_days(&run_week()).open(MONDAY).unwrap());
    assert!(day.candle_iv().is_none());
    let mut view = View::new(Arc::clone(&day));
    view.advance(crate::clock::unix_second(MONDAY, time!(09:20:00)));
    let (rates, sessions) = (rates(), sessions());
    let contract = crate::exposure::holding::Holding::of(&stored.trades[0], stored.kind)
        .unwrap()
        .contract;
    let pricing = pricing_at(&view, &rates, &sessions, ReadBasis::Minutes).unwrap();
    let read = read_contract(&view, Some(&pricing), &contract, ReadBasis::Minutes).unwrap();
    assert_eq!(read.mid, ATM_CLOSE as f64);
    let (forward, strike) = (pricing.forward_paise / 100.0, STRIKE as f64 / 100.0);
    let (years, rate) = (pricing.years, pricing.rate);
    let again = black76(ChainSide::Call, forward, strike, years, rate, read.sigma).unwrap();
    assert!(
        (again.price - ATM_CLOSE as f64 / 100.0).abs() < 1e-9,
        "{read:?}"
    );
    let saved = (12.0 + 4.0 / 1000.0) / 100.0;
    assert!((read.sigma - saved).abs() > 1e-6, "{read:?}");
}

#[test]
fn a_strike_the_days_chain_file_does_not_list_is_unknown_and_says_so() {
    let empty = tempfile::tempdir().unwrap();
    let outside = Trade {
        strike: Some(STRIKE + 100_000),
        ..sold_call(MONDAY, time!(09:20:00), time!(10:00:00))
    };
    let stored = monday_view(outside);
    let (attributed, _) = attribute(empty.path(), Some(&run_week()), &stored);
    let row = row_on(&attributed, MONDAY);
    assert_eq!(row.unknown.as_deref(), Some(NOT_IN_CHAIN_FILE));
    assert_eq!(row.delta, None);
}

#[test]
fn a_day_only_a_coarse_file_holds_is_unknown_as_having_no_minute_file() {
    let empty = tempfile::tempdir().unwrap();
    let trade = sold_call(FRIDAY, time!(09:20:00), time!(10:00:00));
    let stored = hand_view(vec![trade], vec![minute_day(FRIDAY, Some(GROSS))]);
    let (attributed, opened) = attribute(empty.path(), Some(&coarse_week()), &stored);
    assert_eq!(opened, vec![FRIDAY]);
    assert_eq!(
        row_on(&attributed, FRIDAY).unknown.as_deref(),
        Some(NO_MINUTE_FILE)
    );
}

#[test]
fn a_candle_day_with_no_candle_folder_says_so_and_opens_nothing() {
    let empty = tempfile::tempdir().unwrap();
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let (attributed, opened) = attribute(empty.path(), None, &stored);
    assert!(opened.is_empty());
    assert_eq!(
        row_on(&attributed, MONDAY).unknown.as_deref(),
        Some(NO_CANDLE_FOLDER)
    );
}

#[test]
fn a_hybrid_view_reads_its_seconds_day_from_the_archive_and_its_candle_day_from_minutes() {
    let archive = tempfile::tempdir().unwrap();
    let quote = |call: i64, put: i64| Quote {
        strike: STRIKE,
        call: [call, call - 10, call + 10],
        put: [put, put - 10, put + 10],
    };
    let frames = [
        frame(ms(FRIDAY, time!(09:20:00)), &[quote(10_000, 9_000)]),
        frame(ms(FRIDAY, time!(09:25:00)), &[quote(10_500, 8_500)]),
    ];
    write_day(archive.path(), FRIDAY, EXPIRY, &frames);
    let seconds = Trade {
        trade_id: 2,
        entry_price: 9_990,
        exit_price: Some(10_510),
        entry_fill_id: 4,
        exit_fill_id: Some(5),
        ..sold_call(FRIDAY, time!(09:20:00), time!(09:25:00))
    };
    let seconds_gross = -65 * (10_510 - 9_990);
    let mut friday = view_day(FRIDAY, Some(seconds_gross));
    friday.day.data_source = Some(DataSource::Archive);
    let stored = hand_view(
        vec![seconds, sold_call(MONDAY, time!(09:20:00), time!(10:00:00))],
        vec![friday, minute_day(MONDAY, Some(GROSS))],
    );
    let (attributed, opened) = attribute(archive.path(), Some(&run_week()), &stored);
    assert_eq!(opened, vec![FRIDAY, MONDAY]);
    for (date, gross) in [(FRIDAY, seconds_gross), (MONDAY, GROSS)] {
        let row = row_on(&attributed, date);
        assert_eq!(row.unknown, None, "{date}");
        assert_eq!(parts_sum(row) + row.residual.unwrap(), gross, "{date}");
    }
}

fn since_2019() -> (Vec<RiskFreeRateRow>, Vec<SessionRow>) {
    let (mut rates, mut sessions) = (rates(), sessions());
    rates[0].effective_from = date!(2019 - 01 - 01);
    sessions[0].effective_from = date!(2019 - 01 - 01);
    (rates, sessions)
}

fn sold_deep_call(gross: i64) -> StoredView {
    let close = LEVEL - DEEP - 500;
    let trade = Trade {
        strike: Some(DEEP),
        ..hand_trade(
            &Leg {
                id: 1,
                option_type: OptionType::Ce,
                side: Side::Sell,
                expiry: DAY,
                entry: (ms(DAY, time!(09:20:00)), close),
                exit: Some((ms(DAY, time!(14:40:00)), close)),
            },
            DAY,
        )
    };
    hand_view(vec![trade], vec![minute_day(DAY, Some(gross))])
}

#[test]
fn an_option_whose_close_holds_no_volatility_is_split_on_the_iv_of_the_other_side() {
    let (candles, empty) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    expiry_afternoon::write(candles.path());
    let (rates, sessions) = since_2019();
    let stored = sold_deep_call(0);
    let root = Some(candles.path());
    let (attributed, _) = attribute_on(empty.path(), root, &stored, (&rates, &sessions));
    let row = row_on(&attributed, DAY);
    assert_eq!((row.unknown.as_deref(), row.reads_unknown), (None, 0));
    assert!(row.reads > 2, "{row:?}");
    assert_eq!(parts_sum(row) + row.residual.unwrap(), 0);
    let day = Arc::new(stored.minute_days(candles.path()).open(DAY).unwrap());
    let mut view = View::new(day);
    view.advance(crate::clock::unix_second(DAY, time!(14:40:00)));
    let pricing = pricing_at(&view, &rates, &sessions, ReadBasis::Minutes).unwrap();
    let read = |side| {
        let contract = Contract::Option {
            side,
            strike: DEEP,
            expiry: DAY,
        };
        read_contract(&view, Some(&pricing), &contract, ReadBasis::Minutes).unwrap()
    };
    let (call, put) = (read(ChainSide::Call), read(ChainSide::Put));
    assert_eq!(call.sigma, put.sigma);
    assert_eq!(call.mid, (LEVEL - DEEP - 500) as f64);
}

fn noted(attributed: &Attributed) -> Option<String> {
    let folder = tempfile::tempdir().unwrap();
    write_attribution(folder.path(), attributed).unwrap();
    let file = File::open(folder.path().join(ATTRIBUTION_FILE)).unwrap();
    let reader = SerializedFileReader::new(file).unwrap();
    let kept = reader.metadata().file_metadata().key_value_metadata();
    let note = kept.unwrap().iter().find(|entry| entry.key == MINUTES_IV);
    note.and_then(|entry| entry.value.clone())
}

#[test]
fn a_split_that_read_minutes_writes_down_that_their_iv_is_ours_and_one_of_seconds_does_not() {
    let empty = tempfile::tempdir().unwrap();
    let trade = || sold_call(MONDAY, time!(09:20:00), time!(10:00:00));
    let (minutes, _) = attribute(empty.path(), Some(&run_week()), &monday_view(trade()));
    assert_eq!(noted(&minutes).as_deref(), Some("own"));
    let on_seconds = hand_view(vec![trade()], vec![view_day(MONDAY, Some(GROSS))]);
    let (seconds, _) = attribute(empty.path(), None, &on_seconds);
    assert_eq!(noted(&seconds), None);
}
