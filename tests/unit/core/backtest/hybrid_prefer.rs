use super::tests::{
    FIRST_SECOND_DAY, HybridBench, LAST_SECOND_DAY, days_of, fills_of, hybrid_fields,
};
use crate::backtest::hybrid::Prefer;
use crate::backtest::ohlc_support::{MONDAY, put_credit};
use crate::backtest::support::read_only;
use crate::backtest::walk::SOURCE_FALLBACK;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::table::read_table;
use std::path::Path;
use time::Date;

fn fallbacks(folder: &Path) -> Vec<(Date, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .into_iter()
        .filter(|event| event.kind == SOURCE_FALLBACK)
        .map(|event| (event.date, event.detail))
        .collect()
}

#[test]
fn a_minutes_first_run_takes_the_archive_only_where_the_candles_hold_no_day() {
    let bench = HybridBench::new();
    let document = read_only(&put_credit());
    let range = hybrid_fields(MONDAY, LAST_SECOND_DAY);
    let (seconds, first) = bench.run_first(&document, range, Prefer::Seconds);
    first.unwrap();
    let (minutes, second) = bench.run_first(&document, range, Prefer::Minutes);
    let summary = second.unwrap();
    assert_eq!(days_of(minutes.path()), days_of(seconds.path()));
    assert_eq!(fills_of(minutes.path()), fills_of(seconds.path()));
    let label = "Hybrid, minutes first (PRJ-17): 5 days on FYERS candles, 7 days per second from the archive where the candles hold no day (ENG-12); each day names its source";
    assert!(
        summary.metrics.labels.iter().any(|found| found == label),
        "{:?}",
        summary.metrics.labels
    );
    let on_archive = fallbacks(minutes.path());
    assert_eq!(on_archive.len(), 7);
    for (date, detail) in &on_archive {
        assert!(*date >= FIRST_SECOND_DAY, "{date}");
        assert!(detail.contains("FYERS's candles hold no day"), "{detail}");
    }
}

#[test]
fn a_seconds_first_run_says_why_each_candle_day_runs_on_candles() {
    let bench = HybridBench::new();
    let document = read_only(&put_credit());
    let range = hybrid_fields(MONDAY, LAST_SECOND_DAY);
    let (folder, result) = bench.run_first(&document, range, Prefer::Seconds);
    result.unwrap();
    let on_candles = fallbacks(folder.path());
    assert_eq!(on_candles.len(), 5);
    for (date, detail) in &on_candles {
        assert!(*date < FIRST_SECOND_DAY, "{date}");
        assert!(detail.contains("the archive holds no day"), "{detail}");
    }
}
