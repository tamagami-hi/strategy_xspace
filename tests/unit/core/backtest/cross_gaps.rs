use super::{GapDay, RunRecord, crosses_after_gaps};
use crate::results::events::Event;
use crate::results::json::read_json;
use crate::spec::cross_events::CROSS_FIRED;
use serde_json::json;
use time::Date;
use time::macros::date;

fn fired(date: Date, gap: u64, across_unknown: bool) -> Event {
    let detail = json!({
        "condition": "entry",
        "index": 0,
        "gap_seconds": gap,
        "across_unknown": across_unknown,
    });
    Event {
        ts: 0,
        date,
        kind: CROSS_FIRED.to_string(),
        leg: None,
        security_id: None,
        detail: detail.to_string(),
    }
}

fn day(date: Date, longest_gap_seconds: u64) -> GapDay {
    GapDay {
        date,
        longest_gap_seconds,
    }
}

#[test]
fn the_days_with_a_cross_across_a_gap_are_listed_longest_gap_first() {
    let events = [
        fired(date!(2026 - 10 - 26), 120, true),
        fired(date!(2026 - 10 - 26), 900, true),
        fired(date!(2026 - 10 - 27), 3_000, false),
        fired(date!(2026 - 10 - 27), 61, true),
        fired(date!(2026 - 10 - 28), 900, true),
        fired(date!(2026 - 10 - 29), 1_800, true),
    ];
    assert_eq!(
        crosses_after_gaps(&events),
        [
            day(date!(2026 - 10 - 29), 1_800),
            day(date!(2026 - 10 - 26), 900),
            day(date!(2026 - 10 - 28), 900),
            day(date!(2026 - 10 - 27), 61),
        ]
    );
}

#[test]
fn a_cross_between_known_seconds_and_other_events_list_no_day() {
    let mut other = fired(date!(2026 - 10 - 26), 600, true);
    other.kind = "condition_true".to_string();
    let events = [fired(date!(2026 - 10 - 27), 600, false), other];
    assert_eq!(crosses_after_gaps(&events), []);
}

#[test]
fn a_run_record_written_before_the_list_reads_with_none() {
    let path = "../../tests/fixtures/examples/before-positions/run.json";
    let record: RunRecord = read_json(std::path::Path::new(path)).unwrap();
    assert_eq!(record.crosses_after_gaps, None);
    let listed = json!([{ "date": "2026-10-29", "longest_gap_seconds": 1800 }]);
    let read: Vec<GapDay> = serde_json::from_value(listed).unwrap();
    assert_eq!(read, [day(date!(2026 - 10 - 29), 1_800)]);
}
