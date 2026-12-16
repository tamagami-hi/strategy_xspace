use crate::app::{START, TestApp};
use crate::archive::fixtures;
use crate::lot_refresh::audited;
use aws_lc_rs::digest::{SHA256, digest};
use flate2::Compression;
use flate2::write::GzEncoder;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_app::db::tables;
use ssp_app::jobs::lot_days::held_underlyings;
use ssp_app::jobs::queue::{self, Kind};
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use std::io::Write;
use std::path::Path;
use std::time::Duration as Wait;
use tempfile::TempDir;
use time::macros::date;
use time::{Date, Duration, OffsetDateTime};

mod freezes;
mod nse_days;
mod reading;
mod rederived;
mod reread;
mod routes;
mod standing;
mod ticks;

pub const NSE_FIXTURE: &str = include_str!("../../fixtures/lot_days/NSE_FO_contract_29102026.csv");
const SECONDS_BEFORE_1980: i64 = 315_532_800;
const EXPIRY_HOUR_SECONDS: i64 = 14 * 3600 + 1800;

pub struct NseRow<'a> {
    pub kind: &'a str,
    pub symbol: &'a str,
    pub expiry: Date,
    pub lot: i32,
}

pub fn reliance_option() -> NseRow<'static> {
    NseRow {
        kind: "OPTSTK",
        symbol: "RELIANCE",
        expiry: date!(2026 - 11 - 24),
        lot: 500,
    }
}

pub fn header() -> &'static str {
    NSE_FIXTURE.lines().next().unwrap()
}

fn expiry_seconds(expiry: Date) -> i64 {
    expiry.midnight().assume_utc().unix_timestamp() + EXPIRY_HOUR_SECONDS - SECONDS_BEFORE_1980
}

pub fn nse_text(rows: &[NseRow<'_>]) -> String {
    let fields = header().split(',').count();
    let mut text = format!("{}\n", header());
    for (at, row) in rows.iter().enumerate() {
        let mut cells = vec![String::new(); fields];
        cells[0] = (50_000 + at).to_string();
        cells[2] = row.kind.to_string();
        cells[3] = row.symbol.to_string();
        cells[4] = expiry_seconds(row.expiry).to_string();
        cells[8] = row.lot.to_string();
        cells[9] = row.lot.to_string();
        text.push_str(&cells.join(","));
        text.push('\n');
    }
    text
}

pub fn gzipped(text: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

pub fn sha256(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn store_day(span: &Path, folder: &str, file: Option<&[u8]>) {
    let day = folder.trim_end_matches(".partial");
    let path = span.join("nse").join(folder);
    std::fs::create_dir_all(&path).unwrap();
    if let Some(bytes) = file {
        let (year, month, date) = (&day[..4], &day[5..7], &day[8..]);
        let name = format!("NSE_FO_contract_{date}{month}{year}.csv.gz");
        std::fs::write(path.join(name), bytes).unwrap();
    }
}

pub async fn app_with_span(
    at: OffsetDateTime,
    archive: &Path,
    span: &Path,
    url: Option<&str>,
) -> TestApp {
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_SPAN_DIR", span.to_str()),
        ("SSP_LOT_MASTER_URL", url),
    ];
    TestApp::start_at(at, &changes).await
}

pub async fn registered(app: &TestApp) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    while queue::has_pending(&app.pool, Kind::MarketScan)
        .await
        .unwrap()
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "registry_check ran on"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    tokio::time::sleep(Wait::from_millis(100)).await;
}

pub async fn files_read(app: &TestApp, source: &str, count: i64) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let found: i64 = sqlx::query_scalar("select count(*) from lot_files where source = $1")
            .bind(source)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        if found == count {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{found} {source} files read, not {count}"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

pub async fn looked_again(app: &TestApp) {
    app.clock.advance(Duration::minutes(1));
    tokio::time::sleep(Wait::from_millis(150)).await;
}

pub struct InForce<'a> {
    pub underlying: &'a str,
    pub kind: InstrumentKind,
    pub expiry: Date,
    pub lot: i32,
}

pub async fn kept_until(app: &TestApp, wanted: InForce<'_>) -> Vec<LotSizeRow> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let rows = tables::lot_sizes(&app.pool).await.unwrap();
        let found = lot_size_in_force(&rows, wanted.underlying, wanted.kind, wanted.expiry)
            .map(|row| row.lot_size);
        if found == Some(wanted.lot) {
            return rows;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{} {} {} is {found:?}, not {}",
            wanted.underlying,
            wanted.kind.name(),
            wanted.expiry,
            wanted.lot
        );
        looked_again(app).await;
    }
}

pub type DayRow = (String, String, Option<Date>, i32);

pub async fn day_rows(app: &TestApp, day: Date) -> Vec<DayRow> {
    sqlx::query_as(
        "select underlying, instrument_kind, expiry, lot_size from lot_days \
         where day = $1 and source = 'nse' order by 1, 2, 3",
    )
    .bind(day)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub fn lot(underlying: &str, kind: &str, expiry: Date, lot: i32) -> DayRow {
    (underlying.to_string(), kind.to_string(), Some(expiry), lot)
}

#[tokio::test]
async fn every_stored_day_is_read_once_keeping_every_underlying_s_contracts() {
    let span = TempDir::new().unwrap();
    let file = gzipped(NSE_FIXTURE);
    store_day(span.path(), "2026-10-29", Some(&file));
    store_day(span.path(), "2026-10-30.partial", Some(&file));
    store_day(span.path(), "2026-11-02", None);
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 2).await;
    let (november_3, november_24) = (date!(2026 - 11 - 03), date!(2026 - 11 - 24));
    let (december_29, january_26) = (date!(2026 - 12 - 29), date!(2027 - 01 - 26));
    let expected = [
        lot("BANKNIFTY", "index_future", november_24, 30),
        lot("BANKNIFTY", "index_option", november_24, 30),
        lot("INFY", "stock_future", december_29, 400),
        lot("NIFTY", "index_future", november_24, 65),
        lot("NIFTY", "index_option", november_3, 65),
        lot("NIFTY", "index_option", november_24, 65),
        lot("NIFTYFPI", "index_future", november_24, 1100),
        lot("RELIANCE", "stock_future", november_24, 500),
        lot("RELIANCE", "stock_future", december_29, 500),
        lot("RELIANCE", "stock_future", january_26, 250),
        lot("RELIANCE", "stock_option", november_24, 500),
    ];
    for day in [date!(2026 - 10 - 29), date!(2026 - 10 - 30)] {
        assert_eq!(day_rows(&app, day).await, expected, "{day}");
    }
    let named: Vec<(String, String)> = sqlx::query_as(
        "select distinct file_name, file_sha256 from lot_days where day = '2026-10-29'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let file_name = "NSE_FO_contract_29102026.csv.gz".to_string();
    assert_eq!(named, [(file_name, sha256(&file))]);
    looked_again(&app).await;
    assert_eq!(audited(&app, "nse_lots_read").await.len(), 2);
    store_day(span.path(), "2026-11-03", Some(&file));
    looked_again(&app).await;
    files_read(&app, "nse", 3).await;
    assert_eq!(audited(&app, "nse_lots_read").await.len(), 3);
    app.stop().await;
}

#[tokio::test]
async fn a_malformed_day_is_refused_once_naming_why_and_changes_nothing() {
    let span = TempDir::new().unwrap();
    let rows = [NseRow {
        kind: "OPTIDX",
        symbol: "NIFTY",
        expiry: date!(2026 - 11 - 24),
        lot: 75,
    }];
    store_day(span.path(), "2026-10-29", Some(&gzipped(&nse_text(&rows))));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    let before: i64 = sqlx::query_scalar("select count(*) from lot_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    let error: Option<String> = sqlx::query_scalar("select error from lot_files")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(error.as_deref().unwrap().contains("FUTIDX"), "{error:?}");
    let refused = audited(&app, "nse_lots_refused").await;
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0]["date"], "2026-10-29");
    looked_again(&app).await;
    assert_eq!(audited(&app, "nse_lots_refused").await.len(), 1);
    let after: i64 = sqlx::query_scalar("select count(*) from lot_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    app.stop().await;
}

#[tokio::test]
async fn a_lot_nse_revises_is_kept_current_in_lot_sizes_by_first_expiry() {
    let span = TempDir::new().unwrap();
    let mut rows: Vec<NseRow<'_>> = ["OPTIDX", "FUTIDX"]
        .into_iter()
        .map(|kind| NseRow {
            kind,
            symbol: "NIFTY",
            expiry: date!(2026 - 11 - 24),
            lot: 65,
        })
        .collect();
    rows.push(NseRow {
        kind: "OPTIDX",
        symbol: "NIFTY",
        expiry: date!(2027 - 01 - 26),
        lot: 75,
    });
    rows.push(NseRow {
        kind: "FUTSTK",
        symbol: "INFY",
        expiry: date!(2026 - 12 - 29),
        lot: 400,
    });
    rows.push(reliance_option());
    store_day(span.path(), "2026-10-29", Some(&gzipped(&nse_text(&rows))));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    let revised = InForce {
        underlying: "NIFTY",
        kind: InstrumentKind::IndexOption,
        expiry: date!(2027 - 01 - 26),
        lot: 75,
    };
    kept_until(&app, revised).await;
    let added: Vec<(String, String, i32, Date, String, bool)> = sqlx::query_as(
        "select underlying, instrument_kind, lot_size, first_expiry, source, verified \
         from lot_sizes where source like 'nse %'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let source = "nse NSE_FO_contract_29102026.csv.gz 2026-10-29".to_string();
    let row = (
        "NIFTY".to_string(),
        "index_option".to_string(),
        75,
        date!(2027 - 01 - 26),
    );
    assert_eq!(added, [(row.0, row.1, row.2, row.3, source, true)]);
    app.stop().await;
}

#[tokio::test]
async fn the_lot_days_keep_every_scanned_underlying() {
    let (database, pool) = crate::db::TestDatabase::migrated().await;
    let (archive, data) = (crate::market_scan::three_roots(), TempDir::new().unwrap());
    let candles = crate::market_scan::fixtures().join("candles/OHLC");
    crate::market_scan::scan(&pool, archive.path(), Some(&candles), data.path()).await;
    let sources = Sources {
        archive: archive.path().to_path_buf(),
        registry: data.path().join("registry"),
        candles: Some(candles),
    };
    let catalogues = Catalogues::default();
    catalogues.rebuild(&pool, &sources, START).await.unwrap();
    let held = held_underlyings(&catalogues).unwrap();
    let held: Vec<&str> = held.iter().map(String::as_str).collect();
    assert_eq!(
        held,
        [
            "ABB",
            "BANKNIFTY",
            "M&M",
            "NIFTY",
            "RELIANCE",
            "SENSEX",
            "TCS",
            "ZYDUSLIFE"
        ]
    );
    database.drop(Some(pool)).await;
}
