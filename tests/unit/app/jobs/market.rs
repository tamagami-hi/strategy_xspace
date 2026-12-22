use super::*;
use time::macros::date;

#[test]
fn a_span_is_written_as_the_job_s_target_and_read_back() {
    let bounded = Span {
        from: date!(2026 - 09 - 01),
        to: Some(date!(2026 - 09 - 30)),
    };
    let open = Span {
        from: date!(2026 - 10 - 01),
        to: None,
    };
    assert_eq!(
        target(bounded),
        json!({"market_days": {"from": "2026-09-01", "to": "2026-09-30"}})
    );
    assert_eq!(
        target(open),
        json!({"market_days": {"from": "2026-10-01", "to": null}})
    );
    for span in [bounded, open] {
        assert_eq!(span_of(&target(span)), Ok(Some(span)));
    }
    assert_eq!(span_of(&json!({})), Ok(None));
    assert_eq!(span_of(&json!({"after_close": "2026-10-29"})), Ok(None));
}

#[test]
fn a_target_that_is_no_range_of_dates_is_refused() {
    let bad_date = json!({"market_days": {"from": "2026-09-31", "to": null}});
    assert_eq!(
        span_of(&bad_date),
        Err("market_days: 2026-09-31 is not a date".to_string())
    );
    let no_from = json!({"market_days": {"to": "2026-09-30"}});
    let refused = span_of(&no_from).unwrap_err();
    assert!(
        refused.starts_with("market_days is not a range of dates"),
        "{refused}"
    );
}

#[test]
fn a_span_holds_its_first_and_last_days() {
    let span = Span {
        from: date!(2026 - 09 - 01),
        to: Some(date!(2026 - 09 - 30)),
    };
    assert!(span.holds(date!(2026 - 09 - 01)) && span.holds(date!(2026 - 09 - 30)));
    assert!(!span.holds(date!(2026 - 08 - 31)) && !span.holds(date!(2026 - 10 - 01)));
    let open = Span { to: None, ..span };
    assert!(open.holds(date!(2027 - 01 - 01)));
}

#[test]
fn each_underlying_is_merged_once_per_chunk() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let listed = list_chain_days(&archive, None).unwrap();
    let days: Vec<SourceDay> = listed
        .days
        .iter()
        .map(|day| SourceDay {
            underlying: day.underlying,
            date: day.date,
        })
        .collect();
    assert!(days.len() > 2);
    let data = tempfile::tempdir().unwrap();
    let inputs = MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let summary = write(&archive, &inputs, &days, &AtomicBool::new(false));
    let underlyings: BTreeSet<&str> = days.iter().map(|day| day.underlying.name()).collect();
    assert_eq!(summary["merges"], underlyings.len());
    assert_eq!(summary["rows"], days.len());
}
