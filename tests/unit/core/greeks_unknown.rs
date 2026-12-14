use super::*;

#[test]
fn a_quote_names_the_side_of_the_book_it_lacks() {
    assert_eq!(mid_of(Some(100), Some(110)), Ok(105.0));
    assert_eq!(mid_of(Some(100), Some(100)), Ok(100.0));
    assert_eq!(mid_of(None, None), Err(Unknown::NoQuote));
    assert_eq!(mid_of(Some(0), Some(0)), Err(Unknown::NoQuote));
    assert_eq!(mid_of(None, Some(110)), Err(Unknown::NoBid));
    assert_eq!(mid_of(Some(0), Some(110)), Err(Unknown::NoBid));
    assert_eq!(mid_of(Some(100), None), Err(Unknown::NoAsk));
    assert_eq!(mid_of(Some(100), Some(-5)), Err(Unknown::NoAsk));
    assert_eq!(mid_of(Some(110), Some(100)), Err(Unknown::AskUnderBid));
}

#[test]
fn a_volatility_too_small_for_f64_is_no_value_rather_than_a_nan() {
    for sigma in [1e-320, 0.0, -0.2, f64::NAN] {
        assert_eq!(
            black76(Side::Call, 100.0, 100.0, 0.01, 0.05, sigma),
            Err(Unknown::Solver),
            "{sigma}"
        );
    }
    let small = black76(Side::Call, 100.0, 100.0, 0.01, 0.05, 1e-50).unwrap();
    assert!(small.delta.is_finite() && small.gamma.is_finite());
    let fine = black76(Side::Call, 100.0, 100.0, 0.01, 0.05, 0.2).unwrap();
    assert!(fine.delta.is_finite() && fine.gamma.is_finite());
}

#[test]
fn every_cause_has_a_code_of_its_own() {
    let causes = [
        Unknown::NoRiskFreeRate,
        Unknown::Unclassified,
        Unknown::NoSession,
        Unknown::Expired,
        Unknown::NoForward,
        Unknown::NoQuote,
        Unknown::NoBid,
        Unknown::NoAsk,
        Unknown::AskUnderBid,
        Unknown::UnderIntrinsic,
        Unknown::OverUpperBound,
        Unknown::Solver,
    ];
    let codes: Vec<&str> = causes.iter().map(|cause| cause.code()).collect();
    assert_eq!(
        codes,
        [
            "no_risk_free_rate",
            "unclassified",
            "no_session",
            "expired",
            "no_forward",
            "no_quote",
            "no_bid",
            "no_ask",
            "ask_under_bid",
            "under_intrinsic",
            "over_upper_bound",
            "solver",
        ]
    );
}
