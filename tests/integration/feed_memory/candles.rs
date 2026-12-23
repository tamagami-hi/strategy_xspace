use super::{PEAK_RSS_CEILING_MIB, WAIT, copy_tree, fixtures, free_address, get, peak_mib};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

const DAY: &str = "from=2024-03-28&to=2024-03-29";
const CHAIN_DAY: &str = "from=2026-10-29&to=2026-10-30";

fn candle_root(root: &Path) -> std::path::PathBuf {
    let candles = root.join("candles");
    copy_tree(&fixtures().join("candles/MEMORY"), &candles);
    copy_tree(
        &fixtures().join("candles/OHLC/1MIN/CHAIN"),
        &candles.join("1MIN/CHAIN"),
    );
    candles
}

fn serving(addr: std::net::SocketAddr, candles: &Path) -> Child {
    Command::new(super::BINARY)
        .env_clear()
        .envs(std::env::vars().filter(|(name, _)| !name.starts_with("SSP_")))
        .env("SSP_FEED_BIND", addr.to_string())
        .env("SSP_REQUIRE_ACCESS", "false")
        .env("SSP_DEV_ACCESS_EMAIL", "memory@test")
        .env("SSP_ARCHIVE_DIR", fixtures().join("archive"))
        .env("SSP_CANDLES_DIR", candles)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn listening(addr: std::net::SocketAddr) {
    let deadline = Instant::now() + WAIT;
    while std::net::TcpStream::connect(addr).is_err() {
        assert!(
            Instant::now() < deadline,
            "the feed never listened on {addr}"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn stocks_path() -> String {
    let keys: String = (0..100)
        .map(|row| format!("&key=EQ:NSE:M{:04}", row * 30))
        .collect();
    format!("/api/feed/v1/candles?timeframe=1m&{DAY}{keys}")
}

fn chain_path() -> String {
    let strikes = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];
    let keys: String = strikes
        .iter()
        .flat_map(|strike| {
            ["CE", "PE"].map(|side| format!("&key=OPT:NFO:NIFTY:2026-11-03:{strike}:{side}"))
        })
        .collect();
    format!("/api/feed/v1/candles?timeframe=1m&greeks=1&{CHAIN_DAY}&key=IDX:NSE:NIFTY{keys}")
}

#[test]
fn two_candle_reads_at_once_stay_under_the_ceiling() {
    let root = tempfile::tempdir().unwrap();
    let candles = candle_root(root.path());
    let addr = free_address();
    let mut feed = serving(addr, &candles);
    listening(addr);
    let (stocks, chain) = std::thread::scope(|scope| {
        let stocks = scope.spawn(|| get(addr, &stocks_path()));
        let chain = scope.spawn(|| get(addr, &chain_path()));
        (stocks.join().unwrap(), chain.join().unwrap())
    });
    let peak = peak_mib(feed.id());
    feed.kill().unwrap();
    feed.wait().unwrap();
    eprintln!(
        "ssp-feed peak resident: {peak} MiB over a 3,000-stock day ({} bytes) and a chain day ({} bytes)",
        stocks.1.len(),
        chain.1.len()
    );
    assert_eq!(stocks.0, 200, "{}", stocks.1);
    assert_eq!(chain.0, 200, "{}", chain.1);
    assert!(stocks.1.contains("EQ:NSE:M2970"));
    assert!(
        peak <= PEAK_RSS_CEILING_MIB,
        "VmHWM {peak} MiB is over {PEAK_RSS_CEILING_MIB} MiB"
    );
}
