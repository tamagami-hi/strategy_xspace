use crate::admin_market::SCAN;
use crate::app::TestApp;
use crate::archive::copy_tree;
use crate::db::TestDatabase;
use crate::market_scan::{fixtures, scan, three_roots};
use reqwest::Method;
use serde_json::Value;
use sqlx::PgPool;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_core::catalogue::build::Query;
use std::fs::{self, OpenOptions, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;
use time::OffsetDateTime;
use time::macros::datetime;

const UNDERLYINGS: &str = "/api/v1/market/underlyings";
const NOW: OffsetDateTime = datetime!(2026-12-16 18:00 UTC);

fn candles() -> PathBuf {
    fixtures().join("candles/OHLC")
}

fn day_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => day_files(&path, found),
            false => found.push(path),
        }
    }
}

fn hidden(root: &Path, equity_too: bool) -> usize {
    let mut found = Vec::new();
    day_files(root, &mut found);
    let equity = root.join("1MIN/EQUITY");
    let hid: Vec<&PathBuf> = found
        .iter()
        .filter(|path| equity_too || !path.starts_with(&equity))
        .collect();
    for path in &hid {
        fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
        OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(path)
            .unwrap();
        fs::set_permissions(path, Permissions::from_mode(0o000)).unwrap();
    }
    hid.len()
}

fn hidden_copy() -> TempDir {
    let copy = TempDir::new().unwrap();
    copy_tree(&candles(), copy.path());
    assert!(hidden(copy.path(), false) > 0);
    copy
}

fn without_root(mut summary: Value) -> Value {
    let candles = summary["candles"].as_object_mut().unwrap();
    candles.remove("root");
    summary["candles"].take()
}

async fn records(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("select to_jsonb(t) - 'scanned_at' from source_days t order by date, source")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn catalogue(pool: &PgPool, archive: &Path, candles: &Path) -> String {
    let sources = Sources {
        archive: archive.to_path_buf(),
        candles: Some(candles.to_path_buf()),
    };
    let catalogues = Catalogues::default();
    catalogues.rebuild(pool, &sources, NOW).await.unwrap();
    format!("{:?}", catalogues.answer(&Query::default()).unwrap())
}

#[tokio::test]
async fn the_scan_and_the_catalogue_read_no_candle_file_but_one_equity_header_per_new_date() {
    let (archive, hid) = (three_roots(), hidden_copy());
    let (readable_db, readable) = TestDatabase::migrated().await;
    let (hidden_db, unreadable) = TestDatabase::migrated().await;
    let (first, second) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let read = scan(&readable, archive.path(), Some(&candles()), first.path()).await;
    let blind = scan(&unreadable, archive.path(), Some(hid.path()), second.path()).await;
    assert_eq!(without_root(blind), without_root(read));
    assert_eq!(records(&unreadable).await, records(&readable).await);
    assert!(hidden(hid.path(), true) > 0);
    assert_eq!(
        catalogue(&unreadable, archive.path(), hid.path()).await,
        catalogue(&readable, archive.path(), &candles()).await
    );
    hidden_db.drop(Some(unreadable)).await;
    readable_db.drop(Some(readable)).await;
}

async fn scans_done(app: &TestApp, at_least: i64) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let (open, done): (i64, i64) = sqlx::query_as(
            "select count(*) filter (where status <> 'done'), count(*) filter (where status = 'done')
             from jobs where kind = 'market_scan'",
        )
        .fetch_one(&app.pool)
        .await
        .unwrap();
        if open == 0 && done >= at_least {
            tokio::time::sleep(Duration::from_millis(200)).await;
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "market_scan did not finish"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn underlyings(candles: &Path, hide: bool) -> Value {
    let archive = three_roots();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", candles.to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    let admin = app.admin().await;
    scans_done(&app, 1).await;
    if hide {
        assert!(hidden(candles, true) > 0);
    }
    let asked = app.call(Method::POST, SCAN, &admin, None).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    scans_done(&app, 2).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let reply = app.call(Method::GET, UNDERLYINGS, &admin, None).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        if reply.body["equity_days_unread"] == 0 {
            app.stop().await;
            return reply.body;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the stock lists were never read: {}",
            reply.text
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn the_underlyings_answer_the_same_over_unreadable_candle_files() {
    let readable = TempDir::new().unwrap();
    copy_tree(&candles(), readable.path());
    let hid = hidden_copy();
    let blind = underlyings(hid.path(), true).await;
    assert_eq!(blind, underlyings(readable.path(), false).await);
}
