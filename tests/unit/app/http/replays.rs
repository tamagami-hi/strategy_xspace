use super::*;
use axum::http::StatusCode as Status;

#[test]
fn a_day_over_the_replays_budget_is_too_large_not_a_failure() {
    let refused = day_refused(&ClockError::OverBudget {
        bytes: 200,
        budget: 100,
    });
    assert_eq!(refused.status, Status::PAYLOAD_TOO_LARGE);
    assert_eq!(refused.code, "too_large");
}

#[test]
fn any_other_day_error_stays_a_failure() {
    let refused = day_refused(&ClockError::Prefetch("a decoder bug".to_string()));
    assert_eq!(refused.status, Status::INTERNAL_SERVER_ERROR);
}
