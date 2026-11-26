use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_whose_request_went_away_keeps_the_next_read_waiting_until_it_ends() {
    let (started, has_started) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let first = tokio::spawn(read_alone(move || {
        started.send(()).expect("the test waits for the first read");
        released.recv().expect("the test releases the first read");
    }));
    tokio::task::spawn_blocking(move || has_started.recv())
        .await
        .expect("the wait runs")
        .expect("the first read starts");
    first.abort();
    assert!(first.await.is_err());
    let ran = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&ran);
    let second = tokio::spawn(read_alone(move || seen.store(true, Ordering::SeqCst)));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!ran.load(Ordering::SeqCst));
    release.send(()).expect("the first read is still waiting");
    second
        .await
        .expect("the second request runs")
        .expect("the second read runs");
    assert!(ran.load(Ordering::SeqCst));
}
