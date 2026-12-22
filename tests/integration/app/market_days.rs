use crate::app::{Auth, TestApp};
use crate::archive::{PRICED_DAY, archive_copy, write_day, write_priced_day};
use crate::db::TestDatabase;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::tables;
use ssp_app::jobs::queue::{self, Kind};
use ssp_app::jobs::{market as job_market, market_scan};
use ssp_core::archive::layout::Underlying;
use ssp_core::market_table::minutes::{dates_held, minutes_file};
use ssp_core::market_table::rows::{MarketRow, market_file, merge_into, write_market_days};
use ssp_core::results::table::read_table;
use ssp_core::scan::{SourceDay, source_of};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration as Wait;
use time::Date;
use time::macros::date;

const RATES: &str = "/api/v1/admin/risk-free-rates";

const NIFTY_DAYS: [Date; 5] = [
    date!(2026 - 08 - 27),
    date!(2026 - 08 - 31),
    date!(2026 - 09 - 01),
    PRICED_DAY,
    date!(2026 - 10 - 29),
];

const BANKNIFTY_DAY: Date = date!(2026 - 09 - 01);
pub const SESSION_MINUTES: u64 = 385;
const SEPTEMBER_1: Date = date!(2026 - 09 - 01);
pub const OCTOBER_29: Date = date!(2026 - 10 - 29);
pub type Check = (Value, String, Option<Value>);

fn named(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap()
}

fn rows(data: &Path, name: &str) -> Vec<MarketRow> {
    let file = market_file(data, named(name));
    assert!(file.exists(), "{} was not written", file.display());
    read_table::<MarketRow>(&file).unwrap()
}

pub fn row(data: &Path, name: &str, date: Date) -> MarketRow {
    let rows = rows(data, name);
    rows.into_iter().find(|row| row.date == date).unwrap()
}

fn dates(rows: &[MarketRow]) -> Vec<Date> {
    rows.iter().map(|row| row.date).collect()
}

fn every_day() -> Vec<SourceDay> {
    let nifty = NIFTY_DAYS.iter().map(|date| SourceDay {
        underlying: named("NIFTY"),
        date: *date,
    });
    let banknifty = SourceDay {
        underlying: named("BANKNIFTY"),
        date: BANKNIFTY_DAY,
    };
    nifty.chain([banknifty]).collect()
}

pub async fn expected(app: &TestApp, archive: &Path) -> tempfile::TempDir {
    let sessions = tables::sessions(&app.pool).await.unwrap();
    let rates = tables::risk_free_rates(&app.pool).await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    write_market_days(archive, folder.path(), &every_day(), &sessions, &rates).unwrap();
    folder
}

pub async fn market_scans(app: &TestApp) -> Vec<Check> {
    sqlx::query_as(
        "select target, status, progress from jobs where kind = 'market_scan' \
         order by created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn settled(app: &TestApp, count: usize) -> Vec<Check> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    loop {
        let checks = market_scans(app).await;
        if checks.len() == count && checks.iter().all(|(_, status, _)| status == "done") {
            return checks;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{count} market scans did not settle: {checks:?}"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

pub fn market(check: &Check) -> &Value {
    &check.2.as_ref().unwrap()["market"]
}

pub async fn start(archive: &Path) -> TestApp {
    let root = archive.to_str().unwrap();
    TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await
}

async fn enter(app: &TestApp, admin: &Auth, from: &str, pct: &str) -> (u16, Value) {
    let body = json!({"effective_from": from, "rate_pct": pct});
    let reply = app.call(Method::POST, RATES, admin, Some(body)).await;
    (reply.status, reply.body)
}

fn tampered(data: &Path, name: &str, days: &[Date]) {
    let rows = days
        .iter()
        .map(|date| MarketRow {
            date: *date,
            spot_open: Some(1),
            spot_close: Some(1),
            vix_open: None,
            vix_close: None,
            realised_var_1s: None,
            atm_iv_open: None,
            atm_iv_close: None,
        })
        .collect();
    merge_into(&market_file(data, named(name)), rows).unwrap();
}

fn near_twelve(iv: Option<f64>) -> bool {
    iv.is_some_and(|iv| (iv - 0.12).abs() < 5e-4)
}

#[tokio::test]
async fn market_scan_writes_the_market_row_of_each_day_it_accepts() {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let app = start(archive.path()).await;
    let first = settled(&app, 1).await;
    assert_eq!(
        market(&first[0]),
        &json!({"rows": 6, "minute_rows": 6 * SESSION_MINUTES, "refused": [], "merges": 2})
    );
    let data = app.data_path();
    let nifty = rows(data, "NIFTY");
    assert_eq!(dates(&nifty), NIFTY_DAYS);
    assert_eq!(dates(&rows(data, "BANKNIFTY")), [BANKNIFTY_DAY]);
    let unknown = nifty
        .iter()
        .all(|row| row.atm_iv_open.is_none() && row.atm_iv_close.is_none());
    assert!(unknown, "an IV with no rate entered: {nifty:?}");
    let want = expected(&app, archive.path()).await;
    for name in ["NIFTY", "BANKNIFTY"] {
        assert_eq!(rows(data, name), rows(want.path(), name), "{name}");
    }
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, Kind::MarketScan, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    let second = settled(&app, 2).await;
    assert_eq!(
        market(&second[1]),
        &json!({"rows": 0, "minute_rows": 0, "refused": [], "merges": 0})
    );
    assert_eq!(rows(data, "NIFTY"), nifty);
    app.stop().await;
}

#[tokio::test]
async fn a_check_stopped_before_its_market_rows_leaves_them_to_the_next_check() {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::inputs(&pool, data.path(), &json!({}))
        .await
        .unwrap();
    let stop = Arc::new(AtomicBool::new(true));
    let stopped = market_scan::scan(&pool, archive.path(), None, &inputs, &stop).await;
    assert_eq!(stopped, Err(market_scan::STOPPED.to_string()));
    let scans = ssp_app::db::source_days::index(&pool).await.unwrap();
    for day in every_day() {
        let source = source_of(day.underlying);
        assert_eq!(scans.state(day.date, &source), None, "{day:?}");
    }
    for name in ["NIFTY", "BANKNIFTY"] {
        let file = market_file(data.path(), named(name));
        assert!(!file.exists(), "{name}'s rows were written after the stop");
    }
    let go = Arc::new(AtomicBool::new(false));
    let next = market_scan::scan(&pool, archive.path(), None, &inputs, &go).await;
    let next = next.unwrap();
    assert_eq!(next["accepted"], every_day().len());
    let scans = ssp_app::db::source_days::index(&pool).await.unwrap();
    for day in every_day() {
        let source = source_of(day.underlying);
        assert!(scans.accepted(day.date, &source), "{day:?}");
    }
    assert_eq!(
        next["market"],
        json!({"rows": 6, "minute_rows": 6 * SESSION_MINUTES, "refused": [], "merges": 2})
    );
    assert_eq!(dates(&rows(data.path(), "NIFTY")), NIFTY_DAYS);
    assert_eq!(dates(&rows(data.path(), "BANKNIFTY")), [BANKNIFTY_DAY]);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn days_scanned_before_the_minute_table_get_their_minutes_once() {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::inputs(&pool, data.path(), &json!({}))
        .await
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let scan = async || market_scan::scan(&pool, archive.path(), None, &inputs, &stop).await;
    scan().await.unwrap();
    let daily = rows(data.path(), "NIFTY");
    std::fs::remove_dir_all(data.path().join("market/minutes")).unwrap();
    let filled = scan().await.unwrap();
    let every = json!({"rows": 6, "minute_rows": 6 * SESSION_MINUTES, "refused": [], "merges": 2});
    assert_eq!(filled["market"], every);
    let held = dates_held(&minutes_file(data.path(), named("NIFTY"))).unwrap();
    assert_eq!(held.into_iter().collect::<Vec<_>>(), NIFTY_DAYS);
    assert_eq!(rows(data.path(), "NIFTY"), daily);
    let again = scan().await.unwrap();
    let none = json!({"rows": 0, "minute_rows": 0, "refused": [], "merges": 0});
    assert_eq!(again["market"], none);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_day_without_a_session_in_force_is_not_reopened_for_minutes_it_cannot_have() {
    let archive = archive_copy();
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let scan = async || market_scan::scan(&pool, archive.path(), None, &inputs, &stop).await;
    let first = scan().await.unwrap();
    assert_eq!(
        first["market"],
        json!({"rows": 5, "minute_rows": 0, "refused": [], "merges": 2})
    );
    assert!(!minutes_file(data.path(), named("NIFTY")).exists());
    let again = scan().await.unwrap();
    assert_eq!(
        again["market"],
        json!({"rows": 0, "minute_rows": 0, "refused": [], "merges": 0})
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_minutes_file_that_cannot_be_read_fails_the_check() {
    let archive = archive_copy();
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::inputs(&pool, data.path(), &json!({}))
        .await
        .unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let scan = async || market_scan::scan(&pool, archive.path(), None, &inputs, &stop).await;
    scan().await.unwrap();
    let file = minutes_file(data.path(), named("NIFTY"));
    std::fs::write(&file, b"not a parquet file").unwrap();
    let failed = scan().await;
    let named = |error: &String| error.contains(&file.display().to_string());
    assert!(failed.as_ref().is_err_and(named), "{failed:?}");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_rate_entered_or_corrected_writes_the_rows_of_the_days_it_covers_again() {
    let archive = archive_copy();
    write_priced_day(archive.path());
    write_day(
        archive.path(),
        "NIFTYNXT50",
        "2026-10-29",
        "2026-10-29",
        &[],
    );
    let app = start(archive.path()).await;
    let admin = app.admin().await;
    settled(&app, 1).await;
    let data = app.data_path();
    let (status, october) = enter(&app, &admin, "2026-10-01", "5.5").await;
    assert_eq!(status, 201, "{october}");
    let checks = settled(&app, 2).await;
    let open_ended = json!({"market_days": {"from": "2026-10-01", "to": null}});
    assert_eq!(checks[1].0, open_ended);
    assert_eq!(
        market(&checks[1]),
        &json!({"rows": 2, "minute_rows": 2 * SESSION_MINUTES, "refused": [], "merges": 1})
    );
    let priced = row(data, "NIFTY", PRICED_DAY);
    let both = near_twelve(priced.atm_iv_open) && near_twelve(priced.atm_iv_close);
    assert!(both, "{priced:?}");
    assert_eq!(enter(&app, &admin, "2026-10-01", "7").await.0, 409);
    assert_eq!(market_scans(&app).await.len(), 2);
    let want = expected(&app, archive.path()).await;
    assert_eq!(rows(data, "NIFTY"), rows(want.path(), "NIFTY"));
    tampered(data, "NIFTY", &[SEPTEMBER_1, OCTOBER_29]);
    assert_eq!(enter(&app, &admin, "2026-09-01", "6").await.0, 201);
    let checks = settled(&app, 3).await;
    let bounded = json!({"market_days": {"from": "2026-09-01", "to": "2026-09-30"}});
    assert_eq!(checks[2].0, bounded);
    assert_eq!(
        market(&checks[2]),
        &json!({"rows": 2, "minute_rows": 2 * SESSION_MINUTES, "refused": [], "merges": 2})
    );
    let want = expected(&app, archive.path()).await;
    let september = row(want.path(), "NIFTY", SEPTEMBER_1);
    assert_eq!(row(data, "NIFTY", SEPTEMBER_1), september);
    assert_eq!(row(data, "NIFTY", OCTOBER_29).spot_open, Some(1));
    let correction = json!({"rate_pct": "6.5", "note": "the published rate"});
    let path = format!("{RATES}/{}", october["id"]);
    let reply = app
        .call(Method::PATCH, &path, &admin, Some(correction))
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let checks = settled(&app, 4).await;
    assert_eq!(checks[3].0, open_ended);
    let want = expected(&app, archive.path()).await;
    assert_eq!(rows(data, "NIFTY"), rows(want.path(), "NIFTY"));
    let corrected = row(data, "NIFTY", PRICED_DAY).atm_iv_open;
    assert!(corrected.is_some() && corrected != priced.atm_iv_open);
    let unclassified = market_file(data, named("NIFTYNXT50"));
    assert!(!unclassified.exists(), "an unscanned day got a row");
    app.stop().await;
}

#[tokio::test]
async fn a_day_whose_columns_cannot_be_opened_gets_no_row_and_the_job_goes_on() {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let app = start(archive.path()).await;
    let admin = app.admin().await;
    settled(&app, 1).await;
    let data = app.data_path();
    let before = row(data, "NIFTY", OCTOBER_29);
    let file = archive.path().join("INDICES/NIFTY/2026-10-29.bin.zst");
    std::fs::write(&file, b"not a day file").unwrap();
    assert_eq!(enter(&app, &admin, "2026-10-01", "5.5").await.0, 201);
    let checks = settled(&app, 2).await;
    let market = market(&checks[1]);
    assert_eq!(market["rows"], 1, "{market}");
    let refused = market["refused"].as_array().unwrap();
    let named: Vec<(&str, &str)> = refused
        .iter()
        .map(|day| {
            let underlying = day["underlying"].as_str().unwrap();
            (underlying, day["date"].as_str().unwrap())
        })
        .collect();
    assert_eq!(named, [("NIFTY", "2026-10-29")]);
    assert!(!refused[0]["error"].as_str().unwrap().is_empty());
    assert_eq!(row(data, "NIFTY", OCTOBER_29), before);
    let priced = row(data, "NIFTY", PRICED_DAY);
    assert!(near_twelve(priced.atm_iv_open), "{priced:?}");
    app.stop().await;
}
