use super::*;
use crate::archive::chain::columns::{Side, WIRE_ORDER};
use crate::archive::support::{day, day_identity, fixtures, named, spot_value};
use crate::exchange::Exchange;
use crate::greeks::priced::{
    SIX_DAYS_MS, TWELVE, priced_day, reference, six_day_cases, unquoted_then_priced,
};
use crate::registry::support::{fixture_archive, registered};
use serde_json::Value;
use time::Time;
use time::macros::{date, time};

const FIRST_09_01: u64 = 1_788_234_300;

fn session(exchange: Exchange, open: Time, close: Time, from: Date) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment: Segment::Fo,
        open,
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

fn nse(open: Time, close: Time) -> Vec<SessionRow> {
    vec![session(Exchange::Nse, open, close, date!(2024 - 10 - 01))]
}

fn opened(root: &str, underlying: &str, date: &str) -> Arc<DayColumns> {
    let (root, underlying, date) = day_identity(day(root, underlying, date));
    Arc::new(DayColumns::open(&root, underlying, date, &QUOTES).unwrap())
}

fn kept(written: &Value) -> Vec<(u64, i64)> {
    written["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| {
            (
                k["timestamp_ms"].as_u64().unwrap() / 1000 - FIRST_09_01,
                k["mark"].as_i64().unwrap(),
            )
        })
        .collect()
}

fn row(date: Date, spot_open: Option<i64>) -> MarketRow {
    MarketRow {
        date,
        spot_open,
        spot_close: None,
        vix_open: Some(1_400),
        vix_close: None,
        realised_var_1s: Some(1e-8),
        atm_iv_open: None,
        atm_iv_close: Some(0.12),
    }
}

#[test]
fn a_row_holds_its_first_and_last_captured_seconds_inside_the_session() {
    let written = day("archive", "NIFTY", "2026-09-01");
    let nifty = opened("archive", "NIFTY", "2026-09-01");
    let sessions = nse(time!(09:15:01), time!(09:15:13));
    let found = market_row(&nifty, Some(&nifty), &sessions, &[]);
    let inside: Vec<(u64, i64)> = kept(written)
        .into_iter()
        .filter(|(s, _)| (1..13).contains(s))
        .collect();
    assert_eq!(
        inside.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        [1, 2, 3, 4, 10, 11, 12]
    );
    let spot = |mark: i64| 2_456_705 + mark;
    let (first, last) = (inside[0].1, inside[inside.len() - 1].1);
    let step = |a: i64, b: i64| ((spot(b) as f64) / (spot(a) as f64)).ln().powi(2);
    let mark_at = |second: u64| inside.iter().find(|(s, _)| *s == second).unwrap().1;
    let variance = step(mark_at(1), mark_at(2))
        + step(mark_at(10), mark_at(11))
        + step(mark_at(11), mark_at(12));
    let want = MarketRow {
        date: date!(2026 - 09 - 01),
        spot_open: Some(spot(first)),
        spot_close: Some(spot(last)),
        vix_open: Some(1_234 + first),
        vix_close: Some(1_234 + last),
        realised_var_1s: Some(variance),
        atm_iv_open: None,
        atm_iv_close: None,
    };
    assert_eq!(found, want);
    assert_eq!(spot_value(&written["kept"][0], 1), spot(1));
}

#[test]
fn vix_comes_from_nifty_s_chain_and_is_null_without_one() {
    let banknifty = opened("archive", "BANKNIFTY", "2026-09-01");
    let nifty = opened("archive", "NIFTY", "2026-09-01");
    let sessions = nse(time!(09:15), time!(15:30));
    let with = market_row(&banknifty, Some(&nifty), &sessions, &[]);
    assert_eq!(
        (with.spot_open, with.spot_close),
        (Some(2_456_706), Some(2_456_708))
    );
    assert_eq!((with.vix_open, with.vix_close), (Some(1_235), Some(1_250)));
    let without = market_row(&banknifty, None, &sessions, &[]);
    assert_eq!((without.vix_open, without.vix_close), (None, None));
    assert_eq!(without.spot_open, Some(2_456_706));
}

#[test]
fn with_no_session_in_force_every_value_is_null() {
    let nifty = opened("archive", "NIFTY", "2026-09-01");
    let empty = market_row(&nifty, Some(&nifty), &[], &[]);
    let later = nse(time!(09:15), time!(15:30));
    let bse_only = vec![session(
        Exchange::Bse,
        time!(09:15),
        time!(15:30),
        date!(2024 - 10 - 01),
    )];
    let before = vec![session(
        Exchange::Nse,
        time!(09:15),
        time!(15:30),
        date!(2026 - 09 - 02),
    )];
    let blank = MarketRow {
        date: date!(2026 - 09 - 01),
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: None,
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: None,
    };
    assert_eq!(empty, blank);
    assert_eq!(market_row(&nifty, Some(&nifty), &bse_only, &[]), blank);
    assert_eq!(market_row(&nifty, Some(&nifty), &before, &[]), blank);
    let closed = nse(time!(10:00), time!(15:30));
    assert_eq!(market_row(&nifty, Some(&nifty), &closed, &[]), blank);
    assert_ne!(market_row(&nifty, Some(&nifty), &later, &[]), blank);
    let sensex = opened("sensex", "SENSEX", "2026-10-29");
    let on_bse = market_row(&sensex, None, &bse_only, &[]);
    assert_eq!(
        (on_bse.spot_open, on_bse.spot_close),
        (Some(8_204_501), Some(8_204_503))
    );
    let on_nse = market_row(&sensex, None, &later, &[]);
    assert_eq!((on_nse.spot_open, on_nse.realised_var_1s), (None, None));
}

#[test]
fn atm_iv_is_the_mean_of_the_atm_call_s_and_put_s() {
    let all = reference();
    let cases = six_day_cases(&all);
    let (_root, day) = priced_day(&cases, None, None);
    let sessions = vec![
        session(
            Exchange::Nse,
            time!(09:15),
            time!(15:45),
            date!(2026 - 10 - 28),
        ),
        session(
            Exchange::Nse,
            time!(09:15),
            time!(15:40),
            date!(2026 - 10 - 29),
        ),
    ];
    let rates = [RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }];
    let found = market_row(&day, None, &sessions, &rates);
    let (open, close) = (found.atm_iv_open.unwrap(), found.atm_iv_close.unwrap());
    assert!((open - TWELVE).abs() < 5e-4, "{open}");
    assert_eq!(open, close);
    assert_eq!(found.spot_open, Some(2_455_000));
    assert_eq!(found.realised_var_1s, None);
    assert_eq!(market_row(&day, None, &sessions, &[]).atm_iv_open, None);
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(&day), &ids);
    view.advance(day.second(0));
    let chain = view.latest().unwrap();
    let pricing = frame_pricing(&chain, &rates, &sessions).unwrap();
    let atm = chain.atm().unwrap();
    let call = pricing.greeks(&chain, Side::Call, atm).unwrap().iv;
    let put = pricing.greeks(&chain, Side::Put, atm).unwrap().iv;
    assert_ne!(call, put);
    assert_eq!(open, (call + put) / 2.0);
}

#[test]
fn atm_iv_at_the_open_is_read_at_the_first_second_that_prices_it() {
    let all = reference();
    let cases = six_day_cases(&all);
    let root = unquoted_then_priced(&cases, SIX_DAYS_MS);
    let nifty = named("NIFTY");
    let date = date!(2026 - 10 - 28);
    let day = Arc::new(DayColumns::open(root.path(), nifty, date, &WIRE_ORDER).unwrap());
    let sessions = vec![
        session(Exchange::Nse, time!(09:15), time!(15:45), date),
        session(
            Exchange::Nse,
            time!(09:15),
            time!(15:40),
            date!(2026 - 10 - 29),
        ),
    ];
    let rates = [RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }];
    let found = market_row(&day, None, &sessions, &rates);
    assert_eq!(day.second(1), day.second(0) + 1);
    assert!((found.atm_iv_open.unwrap() - TWELVE).abs() < 5e-4);
    assert!((found.atm_iv_close.unwrap() - TWELVE).abs() < 5e-4);
    assert_eq!(market_row(&day, None, &sessions, &[]).atm_iv_open, None);
}

#[test]
fn the_table_carries_ssp_schema_1_and_merges_its_rows_by_date() {
    let data = tempfile::tempdir().unwrap();
    let file = market_file(data.path(), named("SENSEX"));
    assert!(file.ends_with("market/daily/SENSEX.parquet"));
    let (first, second) = (date!(2026 - 10 - 28), date!(2026 - 10 - 29));
    merge_into(&file, vec![row(second, Some(8_204_501)), row(first, None)]).unwrap();
    assert_eq!(
        read_table::<MarketRow>(&file).unwrap(),
        [row(first, None), row(second, Some(8_204_501))]
    );
    merge_into(&file, vec![row(first, Some(8_190_000))]).unwrap();
    assert_eq!(
        read_table::<MarketRow>(&file).unwrap(),
        [row(first, Some(8_190_000)), row(second, Some(8_204_501))]
    );
    let names: Vec<String> = fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["SENSEX.parquet"]);
}

#[test]
fn every_registered_day_gets_its_row_once_in_its_underlying_s_file() {
    let (_registry, registration) = registered(&fixture_archive());
    let data = tempfile::tempdir().unwrap();
    let sessions = nse(time!(09:15), time!(15:40));
    let written = write_market_days(
        &fixture_archive(),
        data.path(),
        &registration.registered,
        &sessions,
        &[],
    );
    let written = written.unwrap();
    assert_eq!(written.rows, 5);
    let names: Vec<String> = written
        .files
        .iter()
        .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["BANKNIFTY.parquet", "NIFTY.parquet"]);
    let nifty: Vec<Date> = read_table::<MarketRow>(&market_file(data.path(), named("NIFTY")))
        .unwrap()
        .iter()
        .map(|row| row.date)
        .collect();
    assert_eq!(
        nifty,
        [
            date!(2026 - 08 - 27),
            date!(2026 - 08 - 31),
            date!(2026 - 09 - 01),
            date!(2026 - 10 - 29)
        ]
    );
    let again = write_market_days(
        &fixture_archive(),
        data.path(),
        &registration.registered,
        &sessions,
        &[],
    );
    assert_eq!(again.unwrap().rows, 5);
    let banknifty = read_table::<MarketRow>(&market_file(data.path(), named("BANKNIFTY"))).unwrap();
    assert_eq!(banknifty.len(), 1);
    assert_eq!(
        (banknifty[0].vix_open, banknifty[0].spot_open),
        (Some(1_235), Some(2_456_706))
    );
}

#[test]
fn a_day_the_archive_does_not_hold_is_reported() {
    let data = tempfile::tempdir().unwrap();
    let missing = [SourceDay {
        underlying: named("NIFTY"),
        date: date!(2026 - 08 - 28),
    }];
    let refused = write_market_days(&fixtures().join("archive"), data.path(), &missing, &[], &[]);
    let found = match refused {
        Err(MarketError::Day {
            underlying,
            date,
            error,
        }) => Some((underlying, date, error.kind())),
        _ => None,
    };
    assert_eq!(
        found,
        Some(("NIFTY".to_string(), date!(2026 - 08 - 28), "missing"))
    );
    assert!(!market_file(data.path(), named("NIFTY")).exists());
}
