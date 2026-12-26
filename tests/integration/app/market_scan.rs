use crate::archive::copy_tree;
use crate::db::TestDatabase;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_app::jobs::{market as job_market, market_scan, past_minutes};
use ssp_core::catalogue::build::Query;
use ssp_core::market_table::rows::MarketRow;
use ssp_core::results::table::read_table;
use ssp_core::tables::RiskFreeRateRow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::OffsetDateTime;
use time::macros::date;

pub(crate) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

pub(crate) fn archive_without(left_out: &str) -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    let indices = fixtures().join("archive").join("INDICES");
    for folder in fs::read_dir(&indices).unwrap() {
        let folder = folder.unwrap().path();
        let underlying = folder.file_name().unwrap().to_string_lossy().into_owned();
        let target = copy.path().join("INDICES").join(&underlying);
        fs::create_dir_all(&target).unwrap();
        for file in fs::read_dir(&folder).unwrap() {
            let name = file.unwrap().file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && format!("{underlying}/{name}") != left_out {
                fs::copy(folder.join(&name), target.join(&name)).unwrap();
            }
        }
    }
    copy
}

fn copy_beside(archive: &tempfile::TempDir, files: &[(&str, &str)]) {
    for (from, to) in files {
        let target = archive.path().join(to);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(from), target).unwrap();
    }
}

pub(crate) fn three_roots() -> tempfile::TempDir {
    let archive = archive_without("");
    copy_beside(
        &archive,
        &[
            (
                "sensex/INDICES/SENSEX/2026-10-29.bin.zst",
                "INDICES/SENSEX/2026-10-29.bin.zst",
            ),
            (
                "matrix/INDICES_FnO/2026-10-29.bin.zst",
                "INDICES_FnO/2026-10-29.bin.zst",
            ),
            (
                "matrix/STOCKS/2026-10-29.bin.zst",
                "STOCKS/2026-10-29.bin.zst",
            ),
            (
                "matrix/STOCKS/2026-10-29.p2.bin.zst",
                "STOCKS/2026-10-29.p2.bin.zst",
            ),
            (
                "matrix/STOCKS/.2026-10-29.bin.zst.q7w1.tmp",
                "STOCKS/.2026-10-29.bin.zst.q7w1.tmp",
            ),
        ],
    );
    archive
}

fn inputs(data: &Path) -> job_market::MarketInputs {
    job_market::MarketInputs {
        data: data.to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    }
}

pub(crate) async fn scan(
    pool: &PgPool,
    archive: &Path,
    candles: Option<&Path>,
    data: &Path,
) -> Value {
    let stop = Arc::new(AtomicBool::new(false));
    let scanned = market_scan::scan(pool, archive, candles, &inputs(data), &stop).await;
    scanned.unwrap()
}

async fn records(pool: &PgPool) -> Vec<(String, String, String, String)> {
    sqlx::query_as("select date::text, source, kind, state from source_days order by date, source")
        .fetch_all(pool)
        .await
        .unwrap()
}

fn market_dates(data: &Path, underlying: &str) -> Vec<String> {
    let file = data.join(format!("market/daily/{underlying}.parquet"));
    let rows = read_table::<MarketRow>(&file).unwrap();
    rows.iter().map(|row| row.date.to_string()).collect()
}

#[tokio::test]
async fn each_source_day_gets_one_record_and_a_second_scan_scans_nothing() {
    let (database, pool) = TestDatabase::migrated().await;
    let (archive, data) = (three_roots(), tempfile::tempdir().unwrap());
    let first = scan(&pool, archive.path(), None, data.path()).await;
    let written = records(&pool).await;
    let archive_days: Vec<_> = written.iter().filter(|row| row.2 != "candle").collect();
    assert_eq!(first["scanned"], archive_days.len(), "{first}");
    assert_eq!(first["already"], 0);
    let accepted = archive_days.iter().filter(|row| row.3 == "accepted");
    assert_eq!(first["accepted"], accepted.count());
    assert!(archive_days.iter().any(|row| row.1 == "STOCKS"));
    assert!(archive_days.iter().any(|row| row.1 == "INDICES_FnO"));
    assert!(archive_days.iter().any(|row| row.1 == "INDICES/SENSEX"));
    assert_eq!(
        first["new_dates"],
        json!(["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"])
    );
    let again = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(again["scanned"], 0, "{again}");
    assert_eq!(again["already"], archive_days.len());
    assert_eq!(again["new_dates"], json!([]));
    assert_eq!(records(&pool).await, written);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_refused_day_is_scanned_again_at_the_next_scan() {
    let (database, pool) = TestDatabase::migrated().await;
    let (archive, data) = (archive_without(""), tempfile::tempdir().unwrap());
    let cut = archive.path().join("INDICES/NIFTY/2026-09-01.bin.zst");
    let whole = fs::read(&cut).unwrap();
    fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    let first = scan(&pool, archive.path(), None, data.path()).await;
    let refused = &first["refused"][0];
    assert_eq!(
        (&refused["source"], &refused["date"]),
        (&json!("INDICES/NIFTY"), &json!("2026-09-01"))
    );
    assert!(refused["reason"].is_string(), "{first}");
    let again = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(again["scanned"], 1, "{again}");
    fs::write(&cut, &whole).unwrap();
    let mended = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(
        (&mended["scanned"], &mended["accepted"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(mended["new_dates"], json!(["2026-09-01"]));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn every_accepted_index_day_gets_its_market_row_and_a_lost_file_is_written_again() {
    let (database, pool) = TestDatabase::migrated().await;
    let (archive, data) = (three_roots(), tempfile::tempdir().unwrap());
    let first = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(first["market"]["rows"], 6, "{first}");
    for (name, days) in [("BANKNIFTY", 1), ("NIFTY", 4), ("SENSEX", 1)] {
        assert_eq!(market_dates(data.path(), name).len(), days, "{name}");
    }
    assert_eq!(
        market_dates(data.path(), "NIFTY"),
        ["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"]
    );
    let again = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(again["market"]["rows"], 0);
    fs::remove_file(data.path().join("market/daily/NIFTY.parquet")).unwrap();
    let lost = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(lost["market"]["rows"], 4);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_candle_root_is_listed_after_the_archive_and_keeps_its_dates_out_of_the_new_dates() {
    let (database, pool) = TestDatabase::migrated().await;
    let (archive, data) = (three_roots(), tempfile::tempdir().unwrap());
    let candles = fixtures().join("candles/OHLC");
    let summary = scan(&pool, archive.path(), Some(&candles), data.path()).await;
    let found = &summary["candles"];
    assert_eq!(found["root_found"], true, "{summary}");
    assert_eq!(found["dates"], 5);
    assert!(found["listed"].as_u64().unwrap() > 0);
    assert_eq!(found["left_out"][0]["days"], 1);
    assert_eq!(
        found["left_out"][0]["source"],
        "OHLC/1MIN/INDEX/NSE/NIFTY100"
    );
    assert_eq!(found["refused"], json!([]));
    assert_eq!(
        found["skipped"],
        json!({"misnamed": 2, "partial": 1, "wrong_year": 1})
    );
    assert!(found.get("new_keys").is_none());
    assert_eq!(
        summary["new_dates"],
        json!(["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"])
    );
    let none = scan(&pool, archive.path(), None, data.path()).await;
    assert_eq!(none["candles"], Value::Null);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn after_a_scan_the_catalogue_lists_every_stock() {
    let (database, pool) = TestDatabase::migrated().await;
    let (archive, data) = (three_roots(), tempfile::tempdir().unwrap());
    let candles = fixtures().join("candles/OHLC");
    scan(&pool, archive.path(), Some(&candles), data.path()).await;
    let sources = Sources {
        archive: archive.path().to_path_buf(),
        candles: None,
    };
    let catalogues = Catalogues::default();
    let now = OffsetDateTime::now_utc();
    catalogues.rebuild(&pool, &sources, now).await.unwrap();
    let scans = catalogues.scans().unwrap();
    assert!(scans.accepted(date!(2026 - 10 - 29), "STOCKS"));
    let catalogue = catalogues.answer(&Query::default()).unwrap();
    let names: Vec<&str> = catalogue
        .underlyings
        .iter()
        .map(|found| found.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "BANKNIFTY",
            "INDIAVIX",
            "NIFTY",
            "SENSEX",
            "ABB",
            "M&M",
            "RELIANCE",
            "ZYDUSLIFE"
        ]
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_scan_s_job_adds_the_past_s_minutes_from_the_candle_root_and_the_admin_rows() {
    let (database, pool) = TestDatabase::migrated().await;
    let (data, candles) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = candles.path().to_path_buf();
    for folder in ["CHAIN/NSE/NIFTY", "INDEX/NSE/NIFTY", "INDEX/NSE/INDIAVIX"] {
        let year = format!("1MIN/{folder}/2025");
        copy_tree(
            &fixtures().join("candles/WHATIF").join(&year),
            &root.join(&year),
        );
    }
    let mut inputs = job_market::inputs(&pool, data.path(), &json!({}))
        .await
        .unwrap();
    inputs.rates.push(RiskFreeRateRow {
        id: 1,
        effective_from: date!(2010 - 01 - 01),
        rate_ppb: 60_000_000,
    });
    let stop = Arc::new(AtomicBool::new(false));
    let first = past_minutes::add(&pool, &root, &inputs, &stop).await;
    assert_eq!(
        (&first["days"], &first["added"]),
        (&json!(1), &json!(1)),
        "{first}"
    );
    assert!(data.path().join("whatif/minutes/NIFTY.parquet").exists());
    let second = past_minutes::add(&pool, &root, &inputs, &stop).await;
    assert_eq!(
        (&second["days"], &second["added"]),
        (&first["days"], &json!(0))
    );
    database.drop(Some(pool)).await;
}
