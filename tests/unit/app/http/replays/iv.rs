use super::*;
use crate::auth::gate::AccessGate;
use crate::catalogue::{Catalogues, Sources};
use crate::clock::SystemClock;
use crate::http::limits::Limits;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use time::macros::date;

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

fn unread_state() -> AppState {
    AppState {
        configured: true,
        db: None,
        gate: Arc::new(AccessGate::Development("dev@example.com".to_string())),
        mcp_gate: Arc::new(crate::auth::mcp::McpGate::Closed),
        clock: Arc::new(SystemClock),
        session_days: 7,
        catalogues: Arc::new(Catalogues::default()),
        sources: Some(Sources {
            archive: PathBuf::from("archive"),
            candles: None,
        }),
        app_data: None,
        lot_refresh_configured: false,
        span_dir: None,
        rates_dir: None,
        candles_dir: None,
        cache_dir: None,
        replays: Arc::default(),
        limits: Arc::new(Limits::default()),
        stock_lists: Arc::default(),
        chain_expiries: Arc::default(),
        lot_rises: Arc::default(),
        undated_rates: Arc::default(),
        what_if: crate::replay::whatif::installed::WhatIf::absent(),
        boards: Arc::default(),
        live: Arc::new(crate::live::desk::Live::of(
            &crate::live::settings::LiveSetup::from_lookup(|_| None),
            None,
        )),
    }
}

#[tokio::test]
async fn an_iv_series_before_any_scan_is_read_is_refused_before_anything_is_read() {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let refused = iv_series(&unread_state(), nifty, date!(2026 - 10 - 29), IvOf::Atm).await;
    let error = refused.unwrap_err();
    assert_eq!(error.code, "scan_unread", "{error:?}");
    assert_eq!(error.status.as_u16(), 409);
}
