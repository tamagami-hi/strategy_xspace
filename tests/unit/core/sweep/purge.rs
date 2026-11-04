use super::*;
use time::Duration;
use time::macros::date;

fn sessions(count: i64) -> Vec<Date> {
    (0..count)
        .map(|place| date!(2026 - 08 - 03) + Duration::days(place))
        .collect()
}

fn span(days: &[Date], entry: usize, exit: usize) -> HoldingSpan {
    HoldingSpan {
        entry: days[entry],
        exit: days[exit],
    }
}

#[test]
fn a_trade_crossing_the_in_sample_boundary_is_purged() {
    let days = sessions(12);
    let spans = [
        span(&days, 1, 2),
        span(&days, 3, 4),
        span(&days, 4, 5),
        span(&days, 4, 7),
        span(&days, 6, 6),
        span(&days, 8, 8),
    ];
    let in_sample = 0..5;
    let training = std::slice::from_ref(&in_sample);
    assert_eq!(purged(&days, training, &spans), vec![2, 3]);
}

#[test]
fn an_intraday_strategy_has_nothing_to_purge() {
    let days = sessions(12);
    let spans: Vec<HoldingSpan> = (0..12).map(|day| span(&days, day, day)).collect();
    assert_eq!(longest_holding(&days, &spans), 0);
    assert_eq!(purged(&days, &[0..5, 7..12], &spans), Vec::<usize>::new());
    assert_eq!(check_embargo(&days, &spans, 0), Ok(()));
}

#[test]
fn a_training_run_ends_where_the_next_test_begins() {
    let days = sessions(12);
    let spans = [span(&days, 2, 3), span(&days, 3, 4), span(&days, 8, 9)];
    assert_eq!(purged(&days, &[0..4, 7..12], &spans), vec![1]);
}

#[test]
fn a_trade_entered_outside_training_is_not_a_training_trade() {
    let days = sessions(12);
    let spans = [span(&days, 5, 8)];
    assert_eq!(purged(&days, &[0..5, 9..12], &spans), Vec::<usize>::new());
}

#[test]
fn a_holding_is_counted_in_sessions_not_calendar_days() {
    let days = vec![
        date!(2026 - 08 - 07),
        date!(2026 - 08 - 10),
        date!(2026 - 08 - 11),
    ];
    assert_eq!(longest_holding(&days, &[span(&days, 0, 1)]), 1);
    assert_eq!(longest_holding(&days, &[span(&days, 0, 2)]), 2);
}

#[test]
fn no_trades_hold_for_nothing() {
    assert_eq!(longest_holding(&sessions(3), &[]), 0);
}

#[test]
fn the_embargo_covers_the_longest_holding_or_is_refused() {
    let days = sessions(12);
    let spans = [span(&days, 1, 2), span(&days, 3, 6)];
    assert_eq!(check_embargo(&days, &spans, 3), Ok(()));
    assert_eq!(
        check_embargo(&days, &spans, 2),
        Err(SplitError::EmbargoTooShort {
            embargo: 2,
            longest: 3
        })
    );
}

#[test]
fn a_holding_lasts_no_longer_than_its_strategy_type_lets_it() {
    let document = |kind: serde_json::Value| {
        crate::backtest::support::edited(|spec| {
            spec["strategy_type"] = kind;
            spec["timing"]["exit_time"] = serde_json::Value::Null;
        })
    };
    let btst = document(serde_json::json!({"type": "btst", "exit_next_day_at": "09:20:00"}));
    let positional = document(serde_json::json!({
        "type": "positional", "entry_dte": 4, "exit_dte": 1, "exit_at": "15:15:00",
    }));
    assert_eq!(
        longest_possible(&crate::backtest::support::example()),
        Some(0)
    );
    assert_eq!(longest_possible(&btst), Some(1));
    assert_eq!(longest_possible(&positional), Some(3));
}
