use super::{Prefer, candle_candidates, fallback_why};
use crate::backtest::input::LeftOut;
use crate::results::daily::DayStatus;
use std::collections::BTreeSet;
use time::macros::date;

#[test]
fn the_chosen_type_wins_a_day_both_sources_hold() {
    let archive_only = date!(2026 - 10 - 19);
    let both = date!(2026 - 10 - 20);
    let candles_only = date!(2026 - 10 - 16);
    let per_second = BTreeSet::from([archive_only, both]);
    let held = vec![candles_only, both];
    assert_eq!(
        candle_candidates(Prefer::Seconds, &per_second, held.clone()),
        BTreeSet::from([candles_only])
    );
    assert_eq!(
        candle_candidates(Prefer::Minutes, &per_second, held),
        BTreeSet::from([candles_only, both])
    );
}

#[test]
fn a_day_on_the_other_source_says_why_the_chosen_one_was_not_used() {
    let day = date!(2026 - 07 - 23);
    let untrusted = LeftOut::new(day, DayStatus::AxisUntrusted, "a schema-1 day");
    let seconds = fallback_why(Prefer::Seconds, day, Some(&untrusted));
    assert!(
        seconds.contains("left out (axis_untrusted: a schema-1 day)"),
        "{seconds}"
    );
    assert!(seconds.contains("runs on FYERS candles"), "{seconds}");
    let absent = fallback_why(Prefer::Seconds, day, None);
    assert!(
        absent.starts_with("the archive holds no day 2026-07-23"),
        "{absent}"
    );
    let minutes = fallback_why(Prefer::Minutes, day, None);
    assert!(
        minutes.contains("runs per second from the archive"),
        "{minutes}"
    );
    assert!(minutes.contains("minutes first"), "{minutes}");
}

#[test]
fn a_preference_is_named_as_run_setup_and_the_api_spell_it() {
    let names: Vec<&str> = Prefer::ALL.into_iter().map(Prefer::name).collect();
    assert_eq!(names, ["seconds", "minutes"]);
    assert_eq!(Prefer::from_name("minutes"), Some(Prefer::Minutes));
    assert_eq!(Prefer::from_name("hybrid"), None);
}
