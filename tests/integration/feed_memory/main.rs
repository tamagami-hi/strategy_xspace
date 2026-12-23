mod candles;
mod lists;

use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, PgPool};
use ssp_app::check_store::run_store;
use ssp_app::cli::StoreArgs;
use ssp_core::archive::layout::Underlying;
use ssp_core::store::codec::Codec;
use ssp_core::store::column::Encoding;
use ssp_core::store::layout::Orientation;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use time::macros::date;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-feed");
const PEAK_RSS_CEILING_MIB: u64 = 160;
const RECORDS: i32 = 1_000;
const STOCKS_HELD: i32 = 250;
const WAIT: Duration = Duration::from_secs(120);
const FIRST_STOCK: &str = "S0001";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn archive_in(root: &Path) -> PathBuf {
    let archive = root.join("archive");
    copy_tree(&fixtures().join("archive"), &archive);
    for folder in ["INDICES_FnO", "STOCKS"] {
        copy_tree(
            &fixtures().join("matrix").join(folder),
            &archive.join(folder),
        );
    }
    archive
}

fn store_in(root: &Path, archive: &Path) -> PathBuf {
    let cache = root.join("store");
    fs::create_dir_all(&cache).unwrap();
    let args = StoreArgs {
        archive: archive.to_path_buf(),
        cache: cache.clone(),
        underlying: Underlying::from_name("NIFTY").unwrap(),
        from: date!(2026 - 08 - 27),
        to: date!(2026 - 10 - 30),
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        },
        limit_mib: 64,
    };
    let mut report = Vec::new();
    assert_eq!(
        run_store(&args, &mut report),
        0,
        "{}",
        String::from_utf8_lossy(&report)
    );
    cache
}

async fn seeded(url: &str) -> PgPool {
    let pool = ssp_app::db::connect_and_migrate(url).await.unwrap();
    sqlx::query(
        "insert into source_days (date, source, kind, state, scanned_at, holdings) \
         select day::date, 'STOCKS', 'archive_matrix', 'accepted', now(), \
         (select jsonb_agg(held) from generate_series(1, $2) stock, \
          lateral (values \
           (jsonb_build_object('key', format('EQ:NSE:S%s', lpad(stock::text, 4, '0')), \
             'lot', 500, 'kite_token', (stock * 7)::text)), \
           (jsonb_build_object('key', format('SFUT:NFO:S%s:%s', lpad(stock::text, 4, '0'), \
             to_char(day::date + 30, 'YYYY-MM-DD')), 'lot', 500)), \
           (jsonb_build_object('key', format('SFUT:NFO:S%s:%s', lpad(stock::text, 4, '0'), \
             to_char(day::date + 60, 'YYYY-MM-DD')), 'lot', 500)), \
           (jsonb_build_object('key', format('SFUT:NFO:S%s:%s', lpad(stock::text, 4, '0'), \
             to_char(day::date + 90, 'YYYY-MM-DD')), 'lot', 500))) as listed(held)) \
         from generate_series('2022-01-01'::date, '2022-01-01'::date + ($1 - 1), '1 day') day",
    )
    .bind(RECORDS)
    .bind(STOCKS_HELD)
    .execute(&pool)
    .await
    .unwrap();
    let held: i64 = sqlx::query_scalar(
        "select sum(jsonb_array_length(holdings)) from source_days where kind = 'archive_matrix'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(held, i64::from(RECORDS) * i64::from(STOCKS_HELD) * 4);
    pool
}

fn get(addr: SocketAddr, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nAccept-Encoding: gzip\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let split = response
        .windows(4)
        .position(|four| four == b"\r\n\r\n")
        .unwrap();
    let head = String::from_utf8_lossy(&response[..split]).to_ascii_lowercase();
    let mut body = response[split + 4..].to_vec();
    if head.contains("transfer-encoding: chunked") {
        body = unchunked(&body);
    }
    if head.contains("content-encoding: gzip") {
        let mut plain = Vec::new();
        flate2::read::GzDecoder::new(body.as_slice())
            .read_to_end(&mut plain)
            .unwrap();
        body = plain;
    }
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, String::from_utf8_lossy(&body).into_owned())
}

fn unchunked(mut chunked: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
        let line = chunked.windows(2).position(|two| two == b"\r\n").unwrap();
        let size = usize::from_str_radix(std::str::from_utf8(&chunked[..line]).unwrap().trim(), 16)
            .unwrap();
        if size == 0 {
            return body;
        }
        let start = line + 2;
        body.extend_from_slice(&chunked[start..start + size]);
        chunked = &chunked[start + size + 2..];
    }
}

fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

fn started(addr: SocketAddr, archive: &Path, cache: &Path, url: &str) -> Child {
    Command::new(BINARY)
        .env_clear()
        .envs(std::env::vars().filter(|(name, _)| !name.starts_with("SSP_")))
        .env("SSP_FEED_BIND", addr.to_string())
        .env("SSP_REQUIRE_ACCESS", "false")
        .env("SSP_DEV_ACCESS_EMAIL", "memory@test")
        .env("SSP_ARCHIVE_DIR", archive)
        .env("SSP_CACHE_DIR", cache)
        .env("SSP_FEED_DATABASE_URL", url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn until_ready(addr: SocketAddr) {
    let ready = format!("/api/feed/v1/instruments?underlying={FIRST_STOCK}&expiry=2024-09-27");
    let deadline = Instant::now() + WAIT;
    while TcpStream::connect(addr).is_err() {
        assert!(
            Instant::now() < deadline,
            "the feed never listened on {addr}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    loop {
        let (status, body) = get(addr, &ready);
        if status == 200 && body.contains(FIRST_STOCK) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the feed never read its records: {body}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn peak_mib(pid: u32) -> u64 {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .unwrap();
    let kib: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kib / 1024
}

async fn database() -> (PgConnection, String, String) {
    let maintenance = std::env::var("SSP_TEST_DATABASE_URL").unwrap();
    let mut connection = PgConnection::connect(&maintenance).await.unwrap();
    let name = format!("ssp_memory_{}", uuid::Uuid::now_v7().simple());
    connection
        .execute(AssertSqlSafe(format!("create database {name}")))
        .await
        .unwrap();
    let (server, _) = maintenance.rsplit_once('/').unwrap();
    let url = format!("{server}/{name}");
    (connection, name, url)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_feed_stays_under_its_ceiling_over_twice_the_live_records() {
    let root = tempfile::tempdir().unwrap();
    let archive = archive_in(root.path());
    let cache = store_in(root.path(), &archive);
    let (mut maintenance, name, url) = database().await;
    let pool = seeded(&url).await;
    let addr = free_address();
    let mut feed = started(addr, &archive, &cache, &url);
    let asked = tokio::task::spawn_blocking(move || {
        until_ready(addr);
        let mut answered = Vec::new();
        for path in [
            "/api/feed/v1/underlyings".to_string(),
            "/api/feed/v1/instruments?underlying=NIFTY&date=2026-10-29".to_string(),
            "/api/feed/v1/instruments?key=EQ%3ANSE%3AS0001".to_string(),
            "/api/feed/v1/seconds?key=IDX:NSE:NIFTY&fields=spot_price&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T09:16:00%2B05:30".to_string(),
            "/api/feed/v1/chain?underlying=NIFTY&ts=2026-10-29T09:15:02%2B05:30".to_string(),
        ] {
            let (status, body) = get(addr, &path);
            answered.push((path, status, body.len()));
        }
        answered
    })
    .await
    .unwrap();
    let peak = peak_mib(feed.id());
    feed.kill().unwrap();
    feed.wait().unwrap();
    pool.close().await;
    maintenance
        .execute(AssertSqlSafe(format!("drop database {name} with (force)")))
        .await
        .unwrap();
    eprintln!("ssp-feed peak resident: {peak} MiB over {asked:?}");
    for (path, status, _) in &asked {
        assert_eq!(*status, 200, "{path}");
    }
    assert!(
        peak <= PEAK_RSS_CEILING_MIB,
        "VmHWM {peak} MiB is over {PEAK_RSS_CEILING_MIB} MiB"
    );
}
