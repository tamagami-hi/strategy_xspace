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

mod with_candles {
    use super::*;
    use ssp_core::feed::candle_files::CandleFiles;
    use ssp_core::feed::candle_keys::Asked;
    use std::collections::BTreeSet;

    fn candles(root: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/candles")
            .join(root)
    }

    async fn with(pool: &PgPool, root: Option<&str>) -> FeedState {
        let mut state = state_of(pool).await;
        state.candles = root.map(|root| {
            Arc::new(CandleFiles {
                root: candles(root),
            })
        });
        state
    }

    async fn every_row(state: &FeedState, asked: &str, limit: usize) -> Vec<Value> {
        let mut rows = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let after = cursor
                .as_deref()
                .map(|key| format!("&cursor={}", key.replace(':', "%3A")))
                .unwrap_or_default();
            let (status, body) = fetch(state, &format!("{asked}&limit={limit}{after}")).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            rows.extend(body["data"].as_array().unwrap().iter().cloned());
            match body["meta"]["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_string()),
                None => return rows,
            }
        }
    }

    fn keys(rows: &[Value]) -> Vec<String> {
        rows.iter()
            .map(|row| row["key"].as_str().unwrap().to_string())
            .collect()
    }

    fn in_key_order<'a>(texts: impl Iterator<Item = &'a String>) -> Vec<String> {
        let ordered: BTreeSet<InstrumentKey> = texts
            .map(|text| InstrumentKey::parse(text).unwrap())
            .collect();
        ordered.iter().map(ToString::to_string).collect()
    }

    fn held(root: &str, name: &str, asked: Asked) -> BTreeSet<String> {
        CandleFiles {
            root: candles(root),
        }
        .listed_keys(name, asked, &|_| false)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect()
    }

    #[tokio::test]
    async fn a_day_both_sources_hold_lists_each_contract_once_with_its_two_facts() {
        let (database, pool) = TestDatabase::migrated().await;
        let asked = "instruments?underlying=NIFTY&date=2026-10-29";
        let archived: BTreeSet<String> =
            keys(&every_row(&with(&pool, None).await, asked, 1_000).await)
                .into_iter()
                .collect();
        let candle = held("OHLC", "NIFTY", Asked::Day(date!(2026 - 10 - 29)));
        assert!(
            !archived.is_disjoint(&candle),
            "the two sources share contracts"
        );
        let joined = every_row(&with(&pool, Some("OHLC")).await, asked, 1_000).await;
        let listed = keys(&joined);
        let united = in_key_order(archived.union(&candle));
        assert_eq!(listed, united, "each contract once, in key order");
        for row in &joined {
            let key = row["key"].as_str().unwrap();
            assert_eq!(row["has_seconds"], archived.contains(key), "{key}");
            let timeframes = row["candle_timeframes"].as_array().unwrap();
            assert_eq!(!timeframes.is_empty(), candle.contains(key), "{key}");
            if !archived.contains(key) {
                assert!(row.get("first_date").is_none(), "{key}");
                assert!(row.get("broker_token").is_none(), "{key}");
            }
        }
        let paged = keys(&every_row(&with(&pool, Some("OHLC")).await, asked, 7).await);
        assert_eq!(paged, listed, "paging loses and repeats nothing");
        database.drop(Some(pool)).await;
    }

    #[tokio::test]
    async fn a_2024_day_lists_candle_contracts_without_seconds_and_a_stock_option_is_sopt() {
        let (database, pool) = TestDatabase::migrated().await;
        let state = with(&pool, Some("OHLC")).await;
        let rows = every_row(
            &state,
            "instruments?underlying=SENSEX&date=2024-03-28",
            1_000,
        )
        .await;
        let candle = held("OHLC", "SENSEX", Asked::Day(date!(2024 - 03 - 28)));
        assert_eq!(keys(&rows), in_key_order(candle.iter()));
        assert!(rows.iter().all(|row| row["has_seconds"] == false));
        assert!(
            rows.iter()
                .all(|row| row["candle_timeframes"].as_array().unwrap().len() == 8)
        );
        let stocks = with(&pool, Some("SIDS")).await;
        let rows = every_row(
            &stocks,
            "instruments?underlying=M%26M&date=2026-10-29&kind=SOPT",
            1_000,
        )
        .await;
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| row["kind"] == "SOPT"));
        database.drop(Some(pool)).await;
    }

    #[tokio::test]
    async fn a_key_is_found_in_either_source_and_a_strike_off_every_axis_is_not() {
        let (database, pool) = TestDatabase::migrated().await;
        let state = with(&pool, Some("OHLC")).await;
        let candle = held("OHLC", "SENSEX", Asked::Day(date!(2024 - 03 - 28)));
        let option = candle.iter().find(|key| key.starts_with("OPT:")).unwrap();
        let (status, body) = fetch(
            &state,
            &format!("instruments?key={}", option.replace(':', "%3A")),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["has_seconds"], false);
        assert_eq!(
            body["data"]["candle_timeframes"].as_array().unwrap().len(),
            8
        );
        let (archived, _) = fetch(
            &with(&pool, None).await,
            "instruments?key=IDX%3ANSE%3ANIFTY",
        )
        .await;
        let (status, body) = fetch(&state, "instruments?key=IDX%3ANSE%3ANIFTY").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["has_seconds"], archived == StatusCode::OK);
        assert_eq!(
            body["data"]["candle_timeframes"].as_array().unwrap().len(),
            8
        );
        let strike: i64 = option.split(':').nth(4).unwrap().parse().unwrap();
        let off = option.replace(&strike.to_string(), &(strike + 1).to_string());
        let (status, body) = fetch(
            &state,
            &format!("instruments?key={}", off.replace(':', "%3A")),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert_eq!(body["error"]["code"], "unknown_security");
        database.drop(Some(pool)).await;
    }

    #[tokio::test]
    async fn a_stock_s_spot_is_listed_on_a_day_whose_list_no_scan_has_read_yet() {
        let (database, pool) = TestDatabase::migrated().await;
        let state = with(&pool, Some("OHLC")).await;
        let asked = "instruments?underlying=M%26M&date=2024-03-28";
        assert!(!state.lists.stocks.read().is_read(date!(2024 - 03 - 28)));
        let rows = every_row(&state, asked, 1_000).await;
        assert_eq!(keys(&rows), ["EQ:NSE:M&M"]);
        assert_eq!(rows[0]["has_seconds"], false);
        assert_eq!(rows[0]["candle_timeframes"].as_array().unwrap().len(), 8);
        let absent = asked.replace("M%26M", "NOSUCH");
        assert!(every_row(&state, &absent, 1_000).await.is_empty());
        database.drop(Some(pool)).await;
    }
}
