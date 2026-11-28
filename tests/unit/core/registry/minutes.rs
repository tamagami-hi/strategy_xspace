use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::{day, day_identity, ltp_day, ltp_frame, named};
use crate::exchange::Exchange;
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE, reference, six_day_cases, unquoted_then_priced};
use crate::registry::market::{MarketRow, write_market_days};
use crate::registry::support::{fixture_archive, registered};
use time::Time;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 28);

fn session(close: Time) -> SessionRow {
    SessionRow {
        id: 3,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
    }
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }]
}

fn at(clock: Time) -> u64 {
    unix_second(DAY, clock) * 1_000
}

fn blank(minute: u16) -> MinuteRow {
    MinuteRow {
        date: DAY,
        minute,
        spot: None,
        atm_straddle: None,
        min_straddle: None,
        atm_iv: None,
    }
}

#[test]
fn a_minute_holds_each_series_last_known_value_inside_it_and_null_without_one() {
    let wide = [(2_490_000, 10_000, 9_000), (2_500_000, 9_000, 9_500)];
    let narrow = [(2_500_000, 9_300, 9_800), (2_510_000, 8_000, 9_000)];
    let unpriced = [(2_500_000, 0, 9_800), (2_510_000, 0, 9_000)];
    let (_root, day) = ltp_day(&[
        ltp_frame(at(time!(09:15:10)), 2_496_000, &wide),
        ltp_frame(at(time!(09:15:59)), 2_503_000, &narrow),
        ltp_frame(at(time!(09:17:05)), 2_496_000, &wide),
        ltp_frame(at(time!(09:17:40)), 2_512_000, &unpriced),
        ltp_frame(at(time!(09:18:00)), 2_512_000, &narrow),
    ]);
    let sessions = [session(time!(15:30))];
    let pricing = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    let rows = minute_rows(&day, pricing);
    assert_eq!(rows.len(), 375);
    let first = MinuteRow {
        spot: Some(2_503_000),
        atm_straddle: Some(19_100),
        min_straddle: Some(17_000),
        ..blank(0)
    };
    let third = MinuteRow {
        spot: Some(2_512_000),
        atm_straddle: Some(18_500),
        min_straddle: Some(18_500),
        ..blank(2)
    };
    let fourth = MinuteRow {
        spot: Some(2_512_000),
        atm_straddle: Some(17_000),
        min_straddle: Some(17_000),
        ..blank(3)
    };
    assert_eq!(rows[..4], [first, blank(1), third, fourth]);
    assert_eq!(rows[374], blank(374));
}

#[test]
fn a_minute_s_atm_iv_is_the_replay_s_atm_iv_at_its_last_priced_frame() {
    let all = reference();
    let cases = six_day_cases(&all);
    let root = unquoted_then_priced(&cases, SIX_DAYS_MS);
    let day = Arc::new(DayColumns::open(root.path(), named("NIFTY"), DAY, &WIRE_ORDER).unwrap());
    let (sessions, rates) = ([session(time!(15:45))], rates());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let rows = minute_rows(&day, pricing);
    assert_eq!(rows.len(), 390);
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(&day), &ids);
    view.advance(day.second(2));
    let last = view.latest().unwrap();
    let want = frame_pricing(&last, &rates, &sessions)
        .unwrap()
        .atm_iv(&last);
    let iv = rows[385].atm_iv.unwrap();
    assert_eq!(Some(iv), want);
    assert!((iv - TWELVE).abs() < 5e-4, "{iv}");
    assert_eq!(rows[384].atm_iv, None);
    let unpriced = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    assert_eq!(minute_rows(&day, unpriced)[385].atm_iv, None);
}

#[test]
fn an_untrusted_axis_keeps_its_spot_and_leaves_every_option_column_null() {
    let (root, underlying, date) = day_identity(day("archive", "NIFTY", "2026-08-27"));
    let untrusted = Arc::new(DayColumns::open(&root, underlying, date, &WIRE_ORDER).unwrap());
    assert!(untrusted.axis_untrusted());
    let sessions = [session(time!(15:30))];
    let pricing = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    let rows = minute_rows(&untrusted, pricing);
    assert!(rows[0].spot.is_some() && rows[10].spot.is_some());
    assert!(rows.iter().all(|row| row.atm_straddle.is_none()
        && row.min_straddle.is_none()
        && row.atm_iv.is_none()));
    let (root, underlying, date) = day_identity(day("archive", "NIFTY", "2026-09-01"));
    let trusted = Arc::new(DayColumns::open(&root, underlying, date, &WIRE_ORDER).unwrap());
    let held = minute_rows(&trusted, pricing);
    assert!(held.iter().any(|row| row.atm_straddle.is_some()));
}

#[test]
fn a_session_s_minutes_run_from_09_15_to_its_close_in_force() {
    let sessions = [session(time!(15:30))];
    assert_eq!(session_minutes(&sessions, "NIFTY", DAY), Some(375));
    assert_eq!(
        session_minutes(&[session(time!(15:40))], "NIFTY", DAY),
        Some(385)
    );
    assert_eq!(
        session_minutes(&[session(time!(15:30:30))], "NIFTY", DAY),
        Some(376)
    );
    assert_eq!(session_minutes(&sessions, "SENSEX", DAY), None);
    assert_eq!(session_minutes(&sessions, "RELIANCE", DAY), None);
    assert_eq!(session_minutes(&[], "NIFTY", DAY), None);
}

fn row(date: Date, minute: u16, spot: Option<i64>) -> MinuteRow {
    MinuteRow {
        date,
        minute,
        spot,
        atm_straddle: spot.map(|spot| spot / 100),
        min_straddle: None,
        atm_iv: spot.map(|spot| spot as f64 / 1e8),
    }
}

#[test]
fn the_table_round_trips_and_a_written_day_replaces_its_rows_whole() {
    let data = tempfile::tempdir().unwrap();
    let file = minutes_file(data.path(), named("SENSEX"));
    assert!(file.ends_with("market/minutes/SENSEX.parquet"));
    let (first, second) = (date!(2026 - 10 - 28), date!(2026 - 10 - 29));
    let both = vec![
        row(second, 0, Some(8_204_501)),
        row(first, 1, None),
        row(first, 0, Some(8_190_000)),
    ];
    merge_minutes(&file, both).unwrap();
    let read = read_minutes(&file).unwrap();
    assert_eq!(
        read,
        [
            row(first, 0, Some(8_190_000)),
            row(first, 1, None),
            row(second, 0, Some(8_204_501))
        ]
    );
    merge_minutes(&file, vec![row(first, 0, Some(8_180_000))]).unwrap();
    assert_eq!(
        read_minutes(&file).unwrap(),
        [
            row(first, 0, Some(8_180_000)),
            row(second, 0, Some(8_204_501))
        ]
    );
    assert_eq!(dates_held(&file).unwrap(), BTreeSet::from([first, second]));
    let names: Vec<String> = fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["SENSEX.parquet"]);
}

#[test]
fn earlier_days_are_the_latest_sessions_strictly_before_the_day() {
    let days = [
        date!(2026 - 10 - 26),
        date!(2026 - 10 - 27),
        date!(2026 - 10 - 28),
    ];
    let rows = vec![
        row(days[0], 0, Some(100)),
        row(days[0], 1, Some(101)),
        row(days[1], 0, Some(200)),
        row(days[1], 2, Some(202)),
        row(days[2], 0, Some(300)),
    ];
    let spot = MinuteSeries::Spot;
    let found = earlier_days(&rows, days[2], spot, 2).unwrap();
    assert_eq!(
        found,
        [
            vec![Some(100.0), Some(101.0)],
            vec![Some(200.0), None, Some(202.0)]
        ]
    );
    assert_eq!(earlier_days(&rows, days[1], spot, 2), None);
    assert_eq!(
        earlier_days(&rows, days[1], spot, 1),
        Some(vec![vec![Some(100.0), Some(101.0)]])
    );
    let after = date!(2026 - 10 - 29);
    assert_eq!(
        earlier_days(&rows, after, MinuteSeries::AtmStraddle, 1),
        Some(vec![vec![Some(3.0)]])
    );
    assert_eq!(
        earlier_days(&rows, after, MinuteSeries::MinStraddle, 1),
        Some(vec![vec![None]])
    );
}

#[test]
fn registration_writes_each_day_s_minutes_beside_its_unchanged_daily_row() {
    let (_registry, registration) = registered(&fixture_archive());
    let data = tempfile::tempdir().unwrap();
    let sessions = [session(time!(15:30))];
    let written = write_market_days(
        &fixture_archive(),
        data.path(),
        &registration.registered,
        &sessions,
        &[],
    );
    let written = written.unwrap();
    assert_eq!((written.rows, written.minute_rows), (5, 5 * 375));
    assert!(minutes_file(data.path(), named("NIFTY")).exists());
    let nifty = read_minutes(&minutes_file(data.path(), named("NIFTY"))).unwrap();
    let dates: BTreeSet<Date> = nifty.iter().map(|row| row.date).collect();
    assert_eq!(dates.len(), 4);
    assert_eq!(nifty.len(), 4 * 375);
    let banknifty = read_minutes(&minutes_file(data.path(), named("BANKNIFTY"))).unwrap();
    assert_eq!(banknifty.len(), 375);
    let names: Vec<String> = MarketRow::fields()
        .iter()
        .map(|field| field.name().clone())
        .collect();
    let daily = [
        "date",
        "spot_open",
        "spot_close",
        "vix_open",
        "vix_close",
        "realised_var_1s",
        "atm_iv_open",
        "atm_iv_close",
    ];
    assert_eq!(names, daily);
}
