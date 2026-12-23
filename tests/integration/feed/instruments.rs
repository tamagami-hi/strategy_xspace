use crate::db::TestDatabase;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde_json::Value;
use sqlx::PgPool;
use ssp_app::db::source_days;
use ssp_core::feed::Feed;
use ssp_core::instrument::InstrumentKey;
use ssp_core::scan::{Holding, ScanKind, ScanRecord, ScanState};
use ssp_feed::gate::Gate;
use ssp_feed::http::{FeedState, Tables, router};
use ssp_feed::limits::{Limits, TARGETS};
use ssp_feed::refresh::{listing_of, tables_of};
use ssp_feed::stream_channel::{STREAM_TARGETS, Streams};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use time::OffsetDateTime;
use time::macros::date;
use tower::ServiceExt;

const STOCK: &str = "EQ:NSE:RELIANCE";
const FUTURE: &str = "SFUT:NFO:RELIANCE:2026-11-27";

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

fn held(key: &str, kite_token: u64) -> Holding {
    Holding {
        key: InstrumentKey::parse(key).unwrap(),
        kite_token: Some(kite_token),
        lot: Some(500),
    }
}

async fn seeded(pool: &PgPool) {
    for date in [date!(2026 - 10 - 29), date!(2026 - 10 - 30)] {
        let (kind, state) = (ScanKind::ArchiveMatrix, ScanState::Accepted);
        let record = ScanRecord {
            holdings: Some(vec![held(STOCK, 738_561), held(FUTURE, 9_001)]),
            ..ScanRecord::unread(date, "STOCKS".to_string(), kind, state)
        };
        source_days::put(pool, &record, OffsetDateTime::UNIX_EPOCH)
            .await
            .unwrap();
    }
}

async fn state_of(pool: &PgPool) -> FeedState {
    let feed = Feed {
        archive: archive(),
        store: None,
    };
    let tables = tables_of(pool, &Tables::default()).await.unwrap();
    FeedState {
        configured: true,
        gate: Arc::new(Gate::Development("consumer".to_string())),
        limits: Arc::new(Limits::new(TARGETS)),
        feed: Arc::new(RwLock::new(Some(Arc::new(feed)))),
        tables: Arc::new(RwLock::new(Arc::new(tables))),
        listing: Arc::new(RwLock::new(Some(Arc::new(
            listing_of(&archive(), 0).unwrap(),
        )))),
        streams: Streams::new(STREAM_TARGETS),
        pool: Some(pool.clone()),
        candles: None,
        lists: Default::default(),
    }
}

async fn fetch(state: &FeedState, path: &str) -> (StatusCode, Value) {
    let request = Request::get(format!("/api/feed/v1/{path}"))
        .body(Body::empty())
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn a_stock_and_its_future_are_found_and_listed_from_the_scan_records() {
    let (database, pool) = TestDatabase::migrated().await;
    seeded(&pool).await;
    let state = state_of(&pool).await;
    let (status, body) = fetch(&state, "instruments?key=EQ%3ANSE%3ARELIANCE").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let row = &body["data"];
    assert_eq!(row["key"], STOCK);
    assert_eq!(row["tradingsymbol"], "RELIANCE");
    assert_eq!(
        (&row["first_date"], &row["last_date"]),
        (&Value::from("2026-10-29"), &Value::from("2026-10-30"))
    );
    assert_eq!(row["broker_token"], "738561");
    let listing = "instruments?underlying=RELIANCE&date=2026-10-30";
    let (status, body) = fetch(&state, listing).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    let listed: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| {
            let key = row["key"].as_str().unwrap();
            (key, row["broker_token"].as_str().unwrap())
        })
        .collect();
    assert_eq!(listed, [(STOCK, "738561"), (FUTURE, "9001")]);
    let (_, body) = fetch(
        &state,
        "instruments?underlying=RELIANCE&date=2026-10-30&kind=SFUT",
    )
    .await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
    let (status, body) = fetch(&state, "instruments?key=EQ:NSE:TCS").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "unknown_security");
    database.drop(Some(pool)).await;
}
