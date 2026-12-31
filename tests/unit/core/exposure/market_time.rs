use super::*;
use crate::archive::chain::columns::Side as ChainSide;
use crate::backtest::support::sessions;
use crate::exposure::attribution::{Attributed, Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::leg::{step, step_by_the_clock};
use crate::exposure::minutes::Mixed;
use crate::exposure::read::{Read, closing_value};
use crate::exposure::rows::{ATTRIBUTION_FILE, AttributionRow, BY_THE_CALENDAR, BY_THE_CLOCK};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::{CALENDAR_DAYS, StoredView, TIME_BY, write_attribution};
use crate::exposure::support::{Leg, hand_trade, hand_view, ms, parts_sum, row_on, view_day};
use crate::exposure::walk::walk;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::trades::{OptionType, Trade};
use crate::results::view::ViewDay;
use crate::tables::SessionRow;
use crate::view::View;
use crate::whatif::clock::tests::{clock, three};
use crate::whatif::held::tests::{rows, what_if};
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};

const TUESDAY: Date = date!(2021 - 01 - 05);
const WEDNESDAY: Date = date!(2021 - 01 - 06);
const EXPIRY: Date = date!(2021 - 01 - 07);
const STRIKE: i64 = 1_400_000;
const LEAST: LeastDays = LeastDays {
    usual: 3,
    scored: 250,
    auctions: 3,
    nights: 1,
};
const NEVER: LeastDays = LeastDays {
    usual: 1_000,
    ..LEAST
};

fn since_2020() -> Vec<SessionRow> {
    let mut sessions = sessions();
    sessions[0].effective_from = date!(2020 - 01 - 01);
    sessions
}

fn sold(id: u32, entry: (Date, Time), exit: (Date, Time)) -> Trade {
    let leg = Leg {
        id,
        option_type: OptionType::Ce,
        side: Side::Sell,
        expiry: EXPIRY,
        entry: (ms(entry.0, entry.1), 10_000),
        exit: Some((ms(exit.0, exit.1), 9_000)),
    };
    Trade {
        strike: Some(STRIKE),
        ..hand_trade(&leg, entry.0)
    }
}

fn minute_day(date: Date, gross: i64) -> ViewDay {
    let mut day = view_day(date, Some(gross));
    day.day.data_source = Some(DataSource::Candles);
    day
}

fn closing(stored: &StoredView, date: Date) -> i64 {
    let day = stored.minute_days(&what_if()).open(date).unwrap();
    let mut view = View::new(Arc::new(day));
    let contract = Contract::Option {
        side: ChainSide::Call,
        strike: STRIKE,
        expiry: EXPIRY,
    };
    let close = unix_second(date, time!(15:30));
    closing_value(&mut view, &contract, close, unix_second(date, time!(9:15))).unwrap()
}

fn over_the_night() -> StoredView {
    let trade = sold(1, (TUESDAY, time!(09:20)), (WEDNESDAY, time!(10:00)));
    let quantity = trade.quantity;
    let without = hand_view(
        vec![trade],
        vec![minute_day(TUESDAY, 0), minute_day(WEDNESDAY, 0)],
    );
    let evening = closing(&without, TUESDAY);
    let days = vec![
        minute_day(TUESDAY, -quantity * (evening - 10_000)),
        minute_day(WEDNESDAY, -quantity * (9_000 - evening)),
    ];
    hand_view(without.trades, days)
}

fn told(stored: &StoredView, time: Option<&MarketTime>) -> Attributed {
    let (rows, sessions) = (rows(), since_2020());
    let tables = rows.tables();
    let mut part = Attribution::new(Given {
        view: "base",
        holdings: stored.holdings(),
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: tables.rates,
            sessions: &sessions,
            step_seconds: STEP_SECONDS,
            time,
        },
        candle_folder: true,
    });
    let empty = tempfile::tempdir().unwrap();
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(&what_if())),
    };
    let stop = AtomicBool::new(false);
    walk(source, part.dates(), &mut part, &mut |_, _| {}, &stop).unwrap();
    part.finish()
}

fn of_a_run(stored: &StoredView, least: LeastDays) -> Option<MarketTime> {
    let read = MarketTime::of_a_run(stored, &what_if(), (rows().tables(), least));
    read.map(Result::unwrap)
}

fn time_of(least: LeastDays) -> MarketTime {
    of_a_run(&over_the_night(), least).unwrap()
}

fn untouched(row: &AttributionRow) -> [Option<i64>; 5] {
    [
        row.gross_pnl,
        row.delta,
        row.gamma,
        row.execution,
        row.unread,
    ]
}

fn read(second: u64, years: f64, sigma: f64) -> Read {
    Read {
        second,
        mid: 0.0,
        forward: 2_450_000.0,
        years,
        sigma,
        delta: 0.5,
        gamma: 0.001,
        theta: -20.0,
        vega: 10.0,
    }
}

#[test]
fn a_step_s_time_is_the_move_the_clock_takes_and_volatility_is_the_rest() {
    let days = [date!(2023 - 03 - 02), date!(2023 - 03 - 03)];
    let clock = clock(three(), &days).unwrap();
    let [from, to] = [time!(10:00), time!(12:00)].map(|at| unix_second(days[0], at));
    let (from, to) = (read(from, 0.004, 0.12), read(to, 0.003, 0.15));
    let kept = (clock.left(to.second) / clock.left(from.second)).sqrt();
    assert!(kept < 1.0 && kept > 0.8, "{kept}");
    let parts = step_by_the_clock(&from, &to, -65.0, &clock);
    let near = |found: f64, want: f64| assert!((found - want).abs() < 1e-6, "{found} for {want}");
    near(parts.theta, 65.0 * 100.0 * 10.0 * 12.0 * (1.0 - kept));
    let whole = -65.0 * 100.0 * 10.0 * 100.0 * (0.15 * 0.75_f64.sqrt() - 0.12);
    near(parts.theta + parts.vega, whole);
    let before = step(&from, &to, -65.0);
    assert_eq!((parts.delta, parts.gamma), (before.delta, before.gamma));
}

#[test]
fn a_volatility_that_only_follows_the_clock_leaves_nothing_to_volatility() {
    let days = [date!(2023 - 03 - 02), date!(2023 - 03 - 03)];
    let clock = clock(three(), &days).unwrap();
    let [from, to] =
        [(days[0], time!(15:00)), (days[1], time!(09:20))].map(|(date, at)| unix_second(date, at));
    let kept = clock.move_kept(from, to);
    let (from, still) = (read(from, 0.004, 0.12), 0.12 * kept * (4.0_f64).sqrt());
    let parts = step_by_the_clock(&from, &read(to, 0.001, still), 1.0, &clock);
    assert!(parts.vega.abs() < 1e-6, "{parts:?}");
    assert!(parts.theta < 0.0, "{parts:?}");
}

#[test]
fn a_position_held_over_a_night_keeps_every_part_but_time_and_volatility() {
    let stored = over_the_night();
    let time = time_of(LEAST);
    let (before, now) = (told(&stored, None), told(&stored, Some(&time)));
    assert_eq!(now.record.time_basis, BY_THE_CLOCK);
    assert!(now.by_the_calendar.is_empty());
    assert_eq!(before.record.time_basis, BY_THE_CALENDAR);
    for date in [TUESDAY, WEDNESDAY] {
        let (old, new) = (row_on(&before, date), row_on(&now, date));
        assert_eq!(new.unknown, None, "{date}");
        assert_eq!(untouched(new), untouched(old), "{date}");
        assert_ne!(new.theta, old.theta, "{date}");
        assert_eq!(
            parts_sum(new) + new.residual.unwrap(),
            new.gross_pnl.unwrap()
        );
    }
    assert_eq!(before.book, now.book);
}

#[test]
fn a_step_that_begins_on_the_expiry_day_goes_by_the_calendar_and_the_night_before_by_the_clock() {
    let into_the_expiry = |exit: Time| {
        let trade = sold(1, (WEDNESDAY, time!(15:00)), (EXPIRY, exit));
        let quantity = trade.quantity;
        let without = hand_view(
            vec![trade],
            vec![minute_day(WEDNESDAY, 0), minute_day(EXPIRY, 0)],
        );
        let evening = closing(&without, WEDNESDAY);
        let days = vec![
            minute_day(WEDNESDAY, -quantity * (evening - 10_000)),
            minute_day(EXPIRY, -quantity * (9_000 - evening)),
        ];
        hand_view(without.trades, days)
    };
    let time = time_of(LEAST);
    let moved = |exit: Time| {
        let stored = into_the_expiry(exit);
        let (before, now) = (told(&stored, None), told(&stored, Some(&time)));
        let theta = |told: &Attributed| row_on(told, EXPIRY).theta.unwrap();
        theta(&now) - theta(&before)
    };
    let (early, late) = (moved(time!(09:20)), moved(time!(12:00)));
    assert_ne!(early, 0);
    assert!((early - late).abs() <= 1, "{early} {late}");
    let of_the_day = sold(1, (EXPIRY, time!(09:20)), (EXPIRY, time!(12:00)));
    let gross = of_the_day.quantity * 1_000;
    let stored = hand_view(vec![of_the_day], vec![minute_day(EXPIRY, gross)]);
    let (before, now) = (told(&stored, None), told(&stored, Some(&time)));
    assert_eq!(now.rows, before.rows);
    let days: Vec<Date> = now.by_the_calendar.into_iter().collect();
    assert_eq!(days, [EXPIRY]);
}

#[test]
fn without_a_clock_every_day_is_told_as_before_and_is_named() {
    let stored = over_the_night();
    let time = time_of(NEVER);
    let (before, now) = (told(&stored, None), told(&stored, Some(&time)));
    assert_eq!(now.rows, before.rows);
    assert_eq!(now.record, before.record);
    let days: Vec<Date> = now.by_the_calendar.into_iter().collect();
    assert_eq!(days, [TUESDAY, WEDNESDAY]);
}

fn noted(attributed: &Attributed) -> [Option<String>; 2] {
    let view = tempfile::tempdir().unwrap();
    write_attribution(view.path(), attributed).unwrap();
    let file = File::open(view.path().join(ATTRIBUTION_FILE)).unwrap();
    let reader = SerializedFileReader::new(file).unwrap();
    let kept = reader.metadata().file_metadata().key_value_metadata();
    let kept = kept.cloned().unwrap_or_default();
    [TIME_BY, CALENDAR_DAYS].map(|key| {
        let entry = kept.iter().find(|entry| entry.key == key);
        entry.and_then(|entry| entry.value.clone())
    })
}

#[test]
fn the_file_notes_by_what_its_time_was_told_and_which_days_went_by_the_calendar() {
    let mut stored = over_the_night();
    let (clock, calendar) = (BY_THE_CLOCK.to_string(), BY_THE_CALENDAR.to_string());
    let time = time_of(LEAST);
    assert_eq!(
        noted(&told(&stored, Some(&time))),
        [Some(clock.clone()), None]
    );
    let days = format!("{TUESDAY},{WEDNESDAY}");
    assert_eq!(noted(&told(&stored, None)), [Some(calendar), Some(days)]);
    let last = sold(2, (EXPIRY, time!(09:20)), (EXPIRY, time!(12:00)));
    let gross = last.quantity * 1_000;
    stored.days.push(minute_day(EXPIRY, gross));
    stored.trades.push(last);
    assert_eq!(
        noted(&told(&stored, Some(&time))),
        [Some(clock), Some(EXPIRY.to_string())]
    );
}

#[test]
fn only_a_run_of_nifty_options_is_given_a_clock() {
    assert!(of_a_run(&over_the_night(), LEAST).is_some());
    let other = StoredView {
        underlying: "BANKNIFTY".to_string(),
        ..over_the_night()
    };
    assert!(of_a_run(&other, LEAST).is_none());
    let share = StoredView {
        kind: crate::exchange::UnderlyingKind::Stock,
        ..over_the_night()
    };
    assert!(of_a_run(&share, LEAST).is_none());
    let mut futures = over_the_night();
    futures.trades[0].option_type = None;
    assert!(of_a_run(&futures, LEAST).is_none());
}
