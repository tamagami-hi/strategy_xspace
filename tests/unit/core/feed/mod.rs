use super::*;

#[test]
fn each_refusal_answers_the_code_and_status_of_the_plans_table() {
    let text = || "x".to_string();
    for (error, code, status) in [
        (FeedError::BadRequest(text()), "bad_request", 400),
        (FeedError::BadTime(text()), "bad_time", 400),
        (FeedError::BadTimeframe(text()), "bad_timeframe", 400),
        (FeedError::UnknownField(text()), "unknown_field", 400),
        (FeedError::UnknownSecurity(text()), "unknown_security", 404),
        (FeedError::NoData(text()), "no_data", 404),
        (FeedError::AxisUntrusted(text()), "axis_untrusted", 409),
        (FeedError::SpanTooLarge(text()), "span_too_large", 413),
        (FeedError::Unconfigured(text()), "unconfigured", 422),
        (FeedError::Internal(text()), "internal", 500),
    ] {
        assert_eq!(error.code(), code);
        assert_eq!(error.status(), status);
    }
}
