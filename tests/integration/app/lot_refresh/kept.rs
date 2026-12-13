use super::*;
use aws_lc_rs::digest::{SHA256, digest};

fn sha256(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

type FileRow = (String, Date, String, Option<String>, i32, Option<String>);

async fn files_of(app: &TestApp) -> Vec<FileRow> {
    sqlx::query_as(
        "select source, day, file_name, file_sha256, lots, error from lot_files order by day",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_downloaded_file_is_kept_whole_and_compressed_under_its_date() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    let (_, status, _) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    let kept = app.data_path().join("lots/dhan/2026-10-30.csv.zst");
    let compressed = std::fs::read(&kept).unwrap();
    assert_eq!(
        zstd::decode_all(compressed.as_slice()).unwrap(),
        FILE.as_bytes()
    );
    let named = (
        "dhan".to_string(),
        date!(2026 - 10 - 30),
        "api-scrip-master-detailed.csv".to_string(),
        Some(sha256(FILE.as_bytes())),
        9,
        None,
    );
    assert_eq!(files_of(&app).await, [named]);
    let summary = &audited(&app, "lot_refresh").await[0];
    assert_eq!(summary["kept"], "lots/dhan/2026-10-30.csv.zst");
    assert_eq!(summary["sha256"], sha256(FILE.as_bytes()));
    app.stop().await;
}

#[tokio::test]
async fn every_underlying_is_recorded_and_only_held_ones_reach_lot_sizes() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    let rows: Vec<(String, String, Option<Date>, i32)> = sqlx::query_as(
        "select underlying, instrument_kind, expiry, lot_size from lot_days \
         where day = '2026-10-30' and source = 'dhan' order by 1, 2, 3",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let row = |underlying: &str, kind: &str, expiry: Option<Date>, lot: i32| {
        (underlying.to_string(), kind.to_string(), expiry, lot)
    };
    let november = Some(date!(2026 - 11 - 24));
    assert_eq!(
        rows,
        [
            row("NIFTY", "index_future", november, 65),
            row("NIFTY", "index_option", november, 65),
            row("RELIANCE", "equity", None, 1),
            row("RELIANCE", "stock_future", november, 500),
            row("RELIANCE", "stock_future", Some(date!(2026 - 12 - 29)), 500),
            row("RELIANCE", "stock_future", Some(date!(2027 - 01 - 26)), 250),
            row("RELIANCE", "stock_option", november, 500),
            row("SENSEX", "index_option", Some(date!(2027 - 02 - 25)), 20),
            row("TCS", "equity", None, 1),
        ]
    );
    let planned: i64 = sqlx::query_scalar(
        "select count(*) from lot_sizes where underlying in ('RELIANCE', 'SENSEX', 'TCS') \
         and source like 'dhan %'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(planned, 0);
    app.stop().await;
}

#[tokio::test]
async fn a_file_that_cannot_be_kept_still_records_the_day_and_says_so() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE - Duration::minutes(1), &url).await;
    let kept = app.data_path().join("lots/dhan/2026-10-30.csv.zst");
    std::fs::create_dir_all(kept.join("in the way")).unwrap();
    app.clock.advance(Duration::minutes(1));
    let (_, status, error) = once_ended(&app, 1).await;
    assert_eq!((status.as_str(), error), ("done", None));
    assert_eq!(dhan_lots(&app).await, 9);
    assert!(
        !app.data_path()
            .join("lots/dhan/2026-10-30.csv.zst.partial")
            .exists()
    );
    let summary = &audited(&app, "lot_refresh").await[0];
    assert_eq!(summary["kept"], serde_json::Value::Null);
    assert!(
        summary["kept_error"]
            .as_str()
            .unwrap()
            .contains("2026-10-30.csv.zst"),
        "{summary}"
    );
    assert_eq!(audited(&app, "lot_file_unkept").await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn a_failed_download_keeps_no_file() {
    let url = served(StatusCode::SERVICE_UNAVAILABLE, "try later").await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    assert!(
        !app.data_path()
            .join("lots/dhan/2026-10-30.csv.zst")
            .exists()
    );
    assert!(files_of(&app).await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn a_second_download_on_the_day_replaces_the_day_s_rows_and_file() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    let admin = app.admin().await;
    let asked = app
        .call(
            Method::POST,
            "/api/v1/admin/market/lot-refresh",
            &admin,
            None,
        )
        .await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    once_ended(&app, 2).await;
    let rows: i64 = sqlx::query_scalar("select count(*) from lot_days where source = 'dhan'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(rows, 9);
    assert_eq!(files_of(&app).await.len(), 1);
    app.stop().await;
}
