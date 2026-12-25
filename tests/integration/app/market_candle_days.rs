use crate::app::{Auth, Reply, TestApp};
use crate::archive::write_day;
use crate::replays::scans_seen;
use reqwest::Method;
use serde_json::{Value, json};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const CANDLE_DAYS: &str = "/api/v1/market/candle-days";
const NO_SKIPS: Value = Value::Null;
const UNCLASSIFIED: &str = "NIFTYNXT50";

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

pub fn candle_root() -> PathBuf {
    fixtures().join("candles/OHLC")
}

pub fn candle_archive() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (from, relative) in [
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("sensex", "INDICES/SENSEX/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
    ] {
        let path = root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(fixtures().join(from).join(relative), path).unwrap();
    }
    write_day(root.path(), UNCLASSIFIED, "2026-10-29", "2026-10-29", &[]);
    root
}

pub struct CandleApp {
    pub app: TestApp,
    pub ann: Auth,
    _archive: tempfile::TempDir,
}

impl CandleApp {
    pub fn holding(app: TestApp, ann: Auth, archive: tempfile::TempDir) -> Self {
        Self {
            app,
            ann,
            _archive: archive,
        }
    }
}

pub async fn candle_app(candles: Option<&Path>) -> CandleApp {
    let archive = candle_archive();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", candles.and_then(Path::to_str)),
    ];
    let app = TestApp::start_with(&changes).await;
    scans_seen(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    CandleApp {
        app,
        ann,
        _archive: archive,
    }
}

async fn days(held: &CandleApp, source: &str) -> Reply {
    let path = format!("{CANDLE_DAYS}?source={source}");
    held.app.call(Method::GET, &path, &held.ann, None).await
}

fn skipped(partial: u64, misnamed: u64, wrong_year: u64) -> Value {
    json!({"partial": partial, "misnamed": misnamed, "wrong_year": wrong_year})
}

fn listed(source: &str, days: Value, skips: Value, runs_from: Value) -> Value {
    let skips = match skips {
        Value::Null => skipped(0, 0, 0),
        given => given,
    };
    json!({
        "source": source,
        "timeframe": "1MIN",
        "step_seconds": 60,
        "days": days,
        "skipped": skips,
        "unreadable": [],
        "reason": null,
        "runs_from": {"options": runs_from},
    })
}

#[tokio::test]
async fn an_index_lists_its_spot_chain_and_vix_days_and_counts_the_files_it_skipped() {
    let held = candle_app(Some(&candle_root())).await;
    let nifty = days(&held, "index:NIFTY").await;
    assert_eq!(nifty.status, 200, "{}", nifty.text);
    let expected = json!([
        {"date": "2018-03-01", "spot": true, "chain": false, "vix": true, "futures": false, "seconds": false},
        {"date": "2018-03-02", "spot": true, "chain": false, "vix": false, "futures": false, "seconds": false},
        {"date": "2026-10-29", "spot": true, "chain": true, "vix": true, "futures": true, "seconds": true, "expiry": "2026-11-03"},
    ]);
    let skips = skipped(1, 2, 1);
    let nifty_from = json!("2026-10-29");
    assert_eq!(
        nifty.body,
        listed("index:NIFTY", expected, skips, nifty_from)
    );
    let sensex = days(&held, "index:SENSEX").await;
    let expected = json!([
        {"date": "2024-03-28", "spot": true, "chain": true, "vix": true, "futures": true, "seconds": false, "expiry": "2024-04-05"}
    ]);
    assert_eq!(
        sensex.body,
        listed("index:SENSEX", expected, NO_SKIPS, Value::Null)
    );
    held.app.stop().await;
}

#[tokio::test]
async fn a_futures_file_alone_makes_no_index_day() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let year = copy.path().join("1MIN/FUTURES/NSE/NIFTY/2026");
    std::fs::copy(
        year.join("2026-10-29.bin.zst"),
        year.join("2026-10-30.bin.zst"),
    )
    .unwrap();
    let held = candle_app(Some(copy.path())).await;
    let reply = days(&held, "index:NIFTY").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let dates: Vec<&Value> = reply.body["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| &day["date"])
        .collect();
    assert_eq!(
        dates,
        [
            &json!("2018-03-01"),
            &json!("2018-03-02"),
            &json!("2026-10-29")
        ]
    );
    assert_eq!(reply.body["days"][2]["futures"], true);
    held.app.stop().await;
}

#[tokio::test]
async fn a_name_the_catalogue_does_not_list_gets_no_days_and_says_why() {
    let held = candle_app(Some(&candle_root())).await;
    crate::market_stock_minutes::read_lists(&held).await;
    for (source, kind, name) in [
        ("index:NIFTY100", "index", "NIFTY100"),
        ("stock:INFY", "stock", "INFY"),
        ("index:RELIANCE", "index", "RELIANCE"),
        ("stock:NIFTY", "stock", "NIFTY"),
    ] {
        let reply = days(&held, source).await;
        assert_eq!(reply.status, 200, "{source}: {}", reply.text);
        assert_eq!(reply.body["days"], json!([]), "{source}");
        let message = match kind {
            "index" => format!(
                "the catalogue lists no index {name}, and the candle files hold no option chain of it, so it is no underlying (SRC-13)"
            ),
            _ => format!(
                "the catalogue lists no stock {name}, and no EQUITY day read lists it, so it is no underlying (SRC-13)"
            ),
        };
        let reason = json!({"code": "not_in_catalogue", "message": message});
        assert_eq!(reply.body["reason"], reason, "{source}");
    }
    held.app.stop().await;
}

#[tokio::test]
async fn an_index_with_no_exchange_classified_reads_no_candle_folder() {
    let held = candle_app(Some(&candle_root())).await;
    let reply = days(&held, &format!("index:{UNCLASSIFIED}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let message = format!("{UNCLASSIFIED} has no exchange classified, so no candle folder is read");
    let reason = json!({"code": "unclassified", "message": message});
    assert_eq!(reply.body["reason"], reason);
    assert_eq!(reply.body["days"], json!([]));
    held.app.stop().await;
}

#[tokio::test]
async fn without_a_candle_folder_the_days_are_unconfigured() {
    let held = candle_app(None).await;
    let reply = days(&held, "index:NIFTY").await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "unconfigured");
    assert_eq!(reply.body["error"]["message"], "no candle data");
    held.app.stop().await;
}

#[tokio::test]
async fn a_source_missing_without_a_prefix_or_naming_nothing_is_refused() {
    let held = candle_app(Some(&candle_root())).await;
    let missing = held
        .app
        .call(Method::GET, CANDLE_DAYS, &held.ann, None)
        .await;
    assert_eq!(missing.status, 400, "{}", missing.text);
    for source in ["NIFTY", "chain:NIFTY", "index:", "stock:"] {
        let reply = days(&held, source).await;
        assert_eq!(reply.status, 400, "{source}: {}", reply.text);
        assert_eq!(
            reply.body["error"]["details"][0]["path"], "source",
            "{source}"
        );
    }
    held.app.stop().await;
}

#[tokio::test]
async fn an_unreadable_folder_is_named_and_its_days_are_missing() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let chain = copy.path().join("1MIN/CHAIN/NSE/NIFTY");
    std::fs::remove_dir_all(&chain).unwrap();
    symlink(&chain, &chain).unwrap();
    let held = candle_app(Some(copy.path())).await;
    let reply = days(&held, "index:NIFTY").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["unreadable"], json!(["1MIN/CHAIN/NSE/NIFTY"]));
    let chains: Vec<&Value> = reply.body["days"].as_array().unwrap().iter().collect();
    assert!(
        chains.iter().all(|day| day["chain"] == false),
        "{}",
        reply.text
    );
    held.app.stop().await;
}
