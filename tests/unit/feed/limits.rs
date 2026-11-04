use super::*;

const SETTINGS: LimitSettings = LimitSettings {
    rate_per_second: 2.0,
    burst: 3.0,
    in_flight: 1,
    wait: Duration::from_millis(20),
    page_bytes: 1024,
};

#[test]
fn a_token_spends_its_burst_refills_at_its_rate_and_another_token_is_untouched() {
    let limits = Limits::new(SETTINGS);
    let start = Instant::now();
    for _ in 0..3 {
        assert!(limits.admit("one", start));
    }
    assert!(!limits.admit("one", start));
    assert!(limits.admit("two", start));
    assert!(limits.admit("one", start + Duration::from_millis(500)));
    assert!(!limits.admit("one", start + Duration::from_millis(500)));
    assert!(limits.admit("one", start + Duration::from_secs(10)));
}

#[tokio::test]
async fn a_request_past_the_in_flight_limit_waits_and_then_gives_up() {
    let limits = Limits::new(SETTINGS);
    let held = limits.slot().await;
    assert!(held.is_some());
    assert!(limits.slot().await.is_none());
    drop(held);
    assert!(limits.slot().await.is_some());
}
