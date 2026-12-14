use super::*;
use crate::archive::{archive_copy, copy_tree};
use reqwest::Method;

const NOVEMBER_24: Date = date!(2026 - 11 - 24);

fn nifty(kind: &'static str, lot: i32) -> NseRow<'static> {
    NseRow {
        kind,
        symbol: "NIFTY",
        expiry: NOVEMBER_24,
        lot,
    }
}

fn a_day_of(nifty_lot: i32) -> Vec<u8> {
    let rows = [
        nifty("OPTIDX", nifty_lot),
        nifty("FUTIDX", 65),
        NseRow {
            kind: "FUTSTK",
            symbol: "INFY",
            expiry: NOVEMBER_24,
            lot: 400,
        },
        reliance_option(),
    ];
    gzipped(&nse_text(&rows))
}

async fn files(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from lot_files")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn nifty_option_lot(app: &TestApp, day: &str) -> Option<i32> {
    sqlx::query_scalar(
        "select lot_size from lot_days where day = $1::date and source = 'nse' \
         and underlying = 'NIFTY' and instrument_kind = 'index_option'",
    )
    .bind(day)
    .fetch_optional(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_partial_day_cut_off_mid_copy_is_never_refused_and_is_read_once_whole() {
    let span = TempDir::new().unwrap();
    let whole = a_day_of(65);
    store_day(
        span.path(),
        "2026-10-29.partial",
        Some(&whole[..whole.len() / 2]),
    );
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    looked_again(&app).await;
    assert_eq!(files(&app).await, 0);
    assert!(audited(&app, "nse_lots_refused").await.is_empty());
    store_day(span.path(), "2026-10-29.partial", Some(&whole));
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    assert_eq!(nifty_option_lot(&app, "2026-10-29").await, Some(65));
    app.stop().await;
}

#[tokio::test]
async fn a_file_that_changes_is_read_again_and_replaces_its_day() {
    let span = TempDir::new().unwrap();
    store_day(span.path(), "2026-10-29", Some(&a_day_of(65)));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    looked_again(&app).await;
    assert_eq!(audited(&app, "nse_lots_read").await.len(), 1);
    let changed = a_day_of(75);
    store_day(span.path(), "2026-10-29", Some(&changed));
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    while nifty_option_lot(&app, "2026-10-29").await != Some(75) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the changed file was not read"
        );
        looked_again(&app).await;
    }
    assert_eq!(audited(&app, "nse_lots_read").await.len(), 2);
    let named: String = sqlx::query_scalar("select file_sha256 from lot_files")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(named, sha256(&changed));
    app.stop().await;
}

#[tokio::test]
async fn an_underlying_registered_later_gets_its_lots_for_days_already_read() {
    let (archive, span) = (archive_copy(), TempDir::new().unwrap());
    store_day(span.path(), "2026-10-29", Some(&gzipped(NSE_FIXTURE)));
    let app = app_with_span(START, archive.path(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    let reliance = "select lot_size, first_expiry, source from lot_sizes \
        where underlying = 'RELIANCE' and instrument_kind = 'stock_future' order by first_expiry";
    let none: Vec<(i32, Date, String)> =
        sqlx::query_as(reliance).fetch_all(&app.pool).await.unwrap();
    assert!(none.is_empty(), "{none:?}");
    let stocks = fixtures().join("../matrix/STOCKS");
    copy_tree(&stocks, &archive.path().join("STOCKS"));
    let admin = app.admin().await;
    let asked = app
        .call(
            Method::POST,
            "/api/v1/admin/market/registry-check",
            &admin,
            None,
        )
        .await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    registered(&app).await;
    let source = "nse NSE_FO_contract_29102026.csv.gz 2026-10-29".to_string();
    let expected = vec![
        (500, NOVEMBER_24, source.clone()),
        (250, date!(2027 - 01 - 26), source),
    ];
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        looked_again(&app).await;
        let found: Vec<(i32, Date, String)> =
            sqlx::query_as(reliance).fetch_all(&app.pool).await.unwrap();
        if found == expected {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "{found:?}");
    }
    app.stop().await;
}
