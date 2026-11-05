use super::*;

const SETTINGS: LimitSettings = LimitSettings {
    rate_per_second: 2.0,
    burst: 3.0,
    in_flight: 1,
    wait: Duration::from_millis(20),
    page_bytes: 1024,
    shared_bytes: 4 << 20,
    shared_most: 2 << 20,
    read_limit: Duration::from_secs(60),
    write_stall: Duration::from_secs(60),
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
    let held = limits.hold(1).await;
    assert!(held.is_some());
    assert!(limits.hold(1).await.is_none());
    drop(held);
    assert!(limits.hold(1).await.is_some());
}

const OF_SHARED: usize = 1 << 20;
const LARGE: usize = 3 << 20;
const ROOMY: LimitSettings = LimitSettings {
    in_flight: 8,
    ..SETTINGS
};

#[tokio::test]
async fn what_small_requests_hold_together_stays_within_the_shared_bytes() {
    let limits = Limits::new(ROOMY);
    let first = limits.hold(2 * OF_SHARED).await;
    let second = limits.hold(2 * OF_SHARED).await;
    assert!(first.is_some() && second.is_some());
    assert!(limits.hold(OF_SHARED).await.is_none());
    drop(second);
    assert!(limits.hold(OF_SHARED).await.is_some());
}

#[tokio::test]
async fn large_requests_go_one_at_a_time_and_leave_the_shared_bytes_alone() {
    let limits = Limits::new(ROOMY);
    let large = limits.hold(LARGE).await;
    assert!(large.is_some());
    assert!(limits.hold(LARGE).await.is_none());
    assert!(limits.hold(4 * OF_SHARED).await.is_none());
    assert!(limits.hold(2 * OF_SHARED).await.is_some());
    drop(large);
    assert!(limits.hold(LARGE).await.is_some());
}

#[tokio::test]
async fn an_answer_being_sent_keeps_its_bodys_bytes_in_the_pool_and_gives_back_the_rest() {
    let limits = Limits::new(ROOMY);
    let answering = limits.hold(2 * OF_SHARED).await.unwrap();
    let taken = limits.hold(OF_SHARED).await;
    assert!(taken.is_some());
    assert!(limits.hold(2 * OF_SHARED).await.is_none());
    let sending = answering.sending(OF_SHARED);
    let reading = limits.hold(2 * OF_SHARED).await;
    assert!(reading.is_some());
    assert!(limits.hold(OF_SHARED).await.is_none());
    drop(sending);
    assert!(limits.hold(OF_SHARED).await.is_some());
}

#[tokio::test]
async fn an_answer_being_sent_gives_back_its_slot() {
    let limits = Limits::new(SETTINGS);
    let answering = limits.hold(OF_SHARED).await.unwrap();
    assert!(limits.hold(OF_SHARED).await.is_none());
    let sending = answering.sending(OF_SHARED);
    assert!(limits.hold(OF_SHARED).await.is_some());
    drop(sending);
}

#[tokio::test]
async fn a_request_of_no_weight_needs_only_a_slot() {
    let limits = Limits::new(ROOMY);
    let first = limits.hold(2 * OF_SHARED).await;
    let second = limits.hold(2 * OF_SHARED).await;
    let large = limits.hold(LARGE).await;
    assert!(first.is_some() && second.is_some() && large.is_some());
    assert!(limits.hold(OF_SHARED).await.is_none());
    assert!(limits.hold(0).await.is_some());
}

#[tokio::test]
async fn a_queue_of_large_requests_does_not_stand_in_front_of_a_small_one() {
    let limits = Arc::new(Limits::new(LimitSettings {
        in_flight: 2,
        wait: Duration::from_secs(5),
        ..SETTINGS
    }));
    let large = limits.hold(LARGE).await;
    let waiting = Arc::clone(&limits);
    let queued = tokio::spawn(async move { waiting.hold(LARGE).await.is_some() });
    tokio::task::yield_now().await;
    let small = tokio::time::timeout(Duration::from_millis(500), limits.hold(OF_SHARED)).await;
    assert!(matches!(small, Ok(Some(_))));
    drop(large);
    assert!(queued.await.unwrap());
}
