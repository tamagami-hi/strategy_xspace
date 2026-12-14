use super::support::{
    Leg, Quote, STRIKE, frame, hand_trade, hand_view, ms, parts_sum, rates, row_on, view_day,
    write_day,
};
use crate::backtest::support::sessions;
use crate::candles::iv::IvForm;
use crate::candles::support::candle_fixtures;
use crate::exposure::attribution::{Attributed, Attribution, Given, NO_MARKET_DATA, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::minutes::{
    MinuteBasis, Mixed, NO_CANDLE_FOLDER, NO_IV_FORM, NO_MINUTE_FILE, NOT_IN_CHAIN_FILE,
};
use crate::exposure::read::{ReadBasis, pricing_at, read_contract};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::registry::table::Registry;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewDay;
use crate::view::View;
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

fn basis(iv: Option<IvForm>) -> MinuteBasis {
    MinuteBasis { folder: true, iv }
}

fn attribute(
    archive: &Path,
    candles: Option<&Path>,
    stored: &StoredView,
    minutes: MinuteBasis,
) -> (Attributed, Vec<Date>) {
    let rates = rates();
    let sessions = sessions();
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &rates,
            sessions: &sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes,
    });
    let opened = part.dates();
    let source = Mixed {
        seconds: stored.sources(archive),
        minutes: candles.map(|root| stored.minute_days(root, minutes.iv)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened.clone(), &mut part, &mut |_, _| {}, &stop).unwrap();
    (part.finish(), opened)
}

#[test]
fn a_candle_day_is_read_from_the_1min_chain_and_its_parts_add_to_its_gross() {
    let empty = tempfile::tempdir().unwrap();
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let (attributed, opened) = attribute(
        empty.path(),
        Some(&run_week()),
        &stored,
        basis(Some(IvForm::Black76)),
    );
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
fn a_minute_read_takes_the_strikes_close_and_the_iv_in_the_runs_form() {
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let days = stored.minute_days(&run_week(), Some(IvForm::Fyers));
    let day = Arc::new(days.open(MONDAY).unwrap());
    let registry = Registry::default();
    let mut view = View::new(Arc::clone(&day), &registry);
    view.advance(crate::clock::unix_second(MONDAY, time!(09:20:00)));
    let (rates, sessions) = (rates(), sessions());
    let contract = crate::exposure::holding::Holding::of(&stored.trades[0], stored.kind)
        .unwrap()
        .contract;
    let read = |basis: ReadBasis<'_>| {
        let pricing = pricing_at(&view, &rates, &sessions, basis);
        read_contract(&view, pricing.as_ref(), &contract, basis).unwrap()
    };
    let fyers = read(ReadBasis::Minutes {
        form: Some(IvForm::Fyers),
        iv: day.candle_iv(),
    });
    assert_eq!(fyers.mid, ATM_CLOSE as f64);
    assert!((fyers.sigma - (12.0 + 4.0 / 1000.0) / 100.0).abs() < 1e-12);
    let black76 = read(ReadBasis::Minutes {
        form: Some(IvForm::Black76),
        iv: None,
    });
    assert_eq!(black76.mid, ATM_CLOSE as f64);
    assert!((black76.sigma - fyers.sigma).abs() > 1e-6);
}

#[test]
fn a_strike_the_days_chain_file_does_not_list_is_unknown_and_says_so() {
    let empty = tempfile::tempdir().unwrap();
    let outside = Trade {
        strike: Some(STRIKE + 100_000),
        ..sold_call(MONDAY, time!(09:20:00), time!(10:00:00))
    };
    let stored = monday_view(outside);
    let (attributed, _) = attribute(
        empty.path(),
        Some(&run_week()),
        &stored,
        basis(Some(IvForm::Black76)),
    );
    let row = row_on(&attributed, MONDAY);
    assert_eq!(row.unknown.as_deref(), Some(NOT_IN_CHAIN_FILE));
    assert_eq!(row.delta, None);
}

#[test]
fn a_day_only_a_coarse_file_holds_is_unknown_as_having_no_minute_file() {
    let empty = tempfile::tempdir().unwrap();
    let trade = sold_call(FRIDAY, time!(09:20:00), time!(10:00:00));
    let stored = hand_view(vec![trade], vec![minute_day(FRIDAY, Some(GROSS))]);
    let (attributed, opened) = attribute(
        empty.path(),
        Some(&coarse_week()),
        &stored,
        basis(Some(IvForm::Black76)),
    );
    assert_eq!(opened, vec![FRIDAY]);
    assert_eq!(
        row_on(&attributed, FRIDAY).unknown.as_deref(),
        Some(NO_MINUTE_FILE)
    );
}

#[test]
fn a_candle_day_with_no_iv_form_or_no_candle_folder_says_which_and_opens_nothing() {
    let empty = tempfile::tempdir().unwrap();
    let stored = monday_view(sold_call(MONDAY, time!(09:20:00), time!(10:00:00)));
    let (attributed, opened) = attribute(empty.path(), Some(&run_week()), &stored, basis(None));
    assert!(opened.is_empty());
    assert_eq!(
        row_on(&attributed, MONDAY).unknown.as_deref(),
        Some(NO_IV_FORM)
    );
    let unset = MinuteBasis {
        folder: false,
        iv: Some(IvForm::Black76),
    };
    let (attributed, opened) = attribute(empty.path(), None, &stored, unset);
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
    let (attributed, opened) = attribute(
        archive.path(),
        Some(&run_week()),
        &stored,
        basis(Some(IvForm::Black76)),
    );
    assert_eq!(opened, vec![FRIDAY, MONDAY]);
    for (date, gross) in [(FRIDAY, seconds_gross), (MONDAY, GROSS)] {
        let row = row_on(&attributed, date);
        assert_eq!(row.unknown, None, "{date}");
        assert_eq!(parts_sum(row) + row.residual.unwrap(), gross, "{date}");
    }
}
