use super::iv_bench::{Bench, Frame, REFERENCE, priced};
use crate::candles::iv::IvForm;
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE};
use crate::results::events::Event;
use crate::spec::cross_events::CROSS_FIRED;
use serde_json::{Value, json};

const CLOSE: u64 = SIX_DAYS_MS / 1000;
const TWENTY_FIVE: f64 = 0.25;
const MIDDLE: i64 = 2_455_000;

fn steady(second: u64, sigma: f64) -> Frame {
    priced(second, MIDDLE, [sigma; 3])
}

fn rising_at_the_close() -> Bench {
    let frames = vec![
        steady(CLOSE - 60, TWELVE),
        steady(CLOSE - 45, TWELVE),
        steady(CLOSE - 30, TWELVE),
        steady(CLOSE - 15, TWELVE),
        steady(CLOSE, TWENTY_FIVE),
    ];
    Bench::new("2026-10-28", &REFERENCE, &frames, None)
        .rated()
        .entering_late_on("atm_iv crosses_above 0.2")
}

fn at(events: &[Event], kind: &str) -> Vec<i64> {
    let found = events.iter().filter(|event| event.kind == kind);
    found.map(|event| event.ts / 1_000).collect()
}

fn fired(events: &[Event]) -> Vec<(i64, Value)> {
    let found = events.iter().filter(|event| event.kind == CROSS_FIRED);
    let detail = |event: &Event| serde_json::from_str(&event.detail).unwrap();
    found
        .map(|event| (event.ts / 1_000, detail(event)))
        .collect()
}

#[test]
fn a_cross_over_closes_with_unknown_frames_between_fires_and_records_its_gap() {
    let events = rising_at_the_close().ended_events(IvForm::Black76);
    assert_eq!(at(&events, "skip_day"), [CLOSE as i64]);
    let detail = json!({
        "condition": "entry",
        "index": 0,
        "gap_seconds": 60,
        "across_unknown": true,
    });
    assert_eq!(fired(&events), [(CLOSE as i64, detail)]);
}

#[test]
fn a_cross_between_known_frames_records_the_seconds_since_the_last_one() {
    let events = rising_at_the_close().ended_events(IvForm::Black76Frames);
    assert_eq!(at(&events, "skip_day"), [CLOSE as i64]);
    let detail = json!({
        "condition": "entry",
        "index": 0,
        "gap_seconds": 15,
        "across_unknown": false,
    });
    assert_eq!(fired(&events), [(CLOSE as i64, detail)]);
}
