use super::tests::{
    FIRST_SECOND_DAY, HybridBench, LAST_SECOND_DAY, days_of, fills_of, hybrid_fields,
};
use crate::backtest::hybrid::{Prefer, refused_in_hybrid};
use crate::backtest::ohlc_support::{FRIDAY, MONDAY, WEDNESDAY, entering_on, spiked};
use crate::backtest::support::read_only;
use crate::results::daily::DailyRow;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::Fill;
use crate::results::table::read_table;
use crate::spec::document::Document;
use std::path::Path;
use time::Date;

const RESTARTED: &str = "warm_up_restarted";
const ON_BARS: &str = "ema(bar(spot, \"5m\").close, 3) > 0";

fn within<T: Clone>(rows: &[T], date: impl Fn(&T) -> Date, range: (Date, Date)) -> Vec<T> {
    rows.iter()
        .filter(|row| (range.0..=range.1).contains(&date(row)))
        .cloned()
        .collect()
}

fn restarts(folder: &Path) -> Vec<(Date, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .into_iter()
        .filter(|event| event.kind == RESTARTED)
        .map(|event| (event.date, event.detail))
        .collect()
}

fn warm_ups(folder: &Path, range: (Date, Date)) -> Vec<(Date, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    let short = events
        .into_iter()
        .filter(|event| event.kind == "warm_up_short");
    within(&short.collect::<Vec<_>>(), |event| event.date, range)
        .into_iter()
        .map(|event| (event.date, event.detail))
        .collect()
}

fn each_source_alone(document: &Document, from: Date) {
    let bench = HybridBench::new();
    let (folder, result) = bench.run(document, hybrid_fields(from, LAST_SECOND_DAY));
    result.unwrap();
    let (ohlc, ohlc_result) = bench.ohlc_over(document, (from, FRIDAY));
    ohlc_result.unwrap();
    let (seconds, seconds_result) = bench.per_second_over(document);
    seconds_result.unwrap();
    let (days, fills) = (days_of(folder.path()), fills_of(folder.path()));
    let day = |row: &DailyRow| row.date;
    let filled = |fill: &Fill| fill.date;
    let (week, later) = ((from, FRIDAY), (FIRST_SECOND_DAY, LAST_SECOND_DAY));
    assert_eq!(within(&days, day, week), days_of(ohlc.path()));
    assert_eq!(within(&days, day, later), days_of(seconds.path()));
    assert_eq!(within(&fills, filled, week), fills_of(ohlc.path()));
    assert_eq!(within(&fills, filled, later), fills_of(seconds.path()));
    assert!(!within(&fills, filled, week).is_empty());
    assert_eq!(warm_ups(folder.path(), week), warm_ups(ohlc.path(), week));
}

#[test]
fn a_hybrid_run_takes_an_expression_that_remembers_earlier_samples() {
    let document = read_only(&entering_on(ON_BARS));
    assert_eq!(refused_in_hybrid(&document), None);
    each_source_alone(&document, MONDAY);
}

#[test]
fn a_bar_indicator_warms_up_again_on_the_first_day_of_the_new_source() {
    let document = read_only(&entering_on(ON_BARS));
    let bench = HybridBench::new();
    let (folder, result) = bench.run(&document, hybrid_fields(MONDAY, LAST_SECOND_DAY));
    result.unwrap();
    let (seconds, seconds_result) = bench.per_second_over(&document);
    seconds_result.unwrap();
    let later = (FIRST_SECOND_DAY, LAST_SECOND_DAY);
    let warmed = warm_ups(seconds.path(), later);
    assert_eq!(
        warmed.first().map(|(date, _)| *date),
        Some(FIRST_SECOND_DAY)
    );
    assert_eq!(warm_ups(folder.path(), later), warmed);
}

#[test]
fn a_duration_counts_the_samples_of_each_day_s_own_source() {
    each_source_alone(&read_only(&entering_on("spot > ema(spot, 2m)")), MONDAY);
}

#[test]
fn a_spike_on_candle_days_reads_the_candles_earlier_sessions() {
    each_source_alone(&spiked(8), WEDNESDAY);
}

#[test]
fn the_first_day_of_the_new_source_says_its_memory_restarted() {
    let bench = HybridBench::new();
    let document = read_only(&entering_on(ON_BARS));
    for prefer in Prefer::ALL {
        let fields = hybrid_fields(MONDAY, LAST_SECOND_DAY);
        let (folder, result) = bench.run_first(&document, fields, prefer);
        result.unwrap();
        let found = restarts(folder.path());
        assert_eq!(found.len(), 1, "{prefer:?}: {found:?}");
        let (date, detail) = &found[0];
        assert_eq!(*date, FIRST_SECOND_DAY);
        assert!(detail.contains("\"from\":\"candles\""), "{detail}");
        assert!(detail.contains("\"to\":\"seconds\""), "{detail}");
        assert!(detail.contains("as at a run's start"), "{detail}");
    }
}

#[test]
fn a_run_of_the_present_sample_has_nothing_to_restart() {
    let bench = HybridBench::new();
    let document = read_only(&entering_on("spot > 0"));
    let (folder, result) = bench.run(&document, hybrid_fields(MONDAY, LAST_SECOND_DAY));
    result.unwrap();
    assert_eq!(restarts(folder.path()), []);
}
