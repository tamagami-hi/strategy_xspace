use super::{PEAK_RSS_CEILING_MIB, WAIT, database, fixtures, free_address, get, peak_mib};
use sqlx::{AssertSqlSafe, Executor};
use ssp_core::scan::candles::equity_source;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const DAYS: i32 = 2_300;
const STOCKS: i32 = 2_400;
const LAST: &str = "LASTREAD";

async fn seeded(url: &str) -> sqlx::PgPool {
    let pool = ssp_app::db::connect_and_migrate(url).await.unwrap();
    sqlx::query(
        "insert into source_days (date, source, kind, state, scanned_at, holdings) \
         select day::date, $1, 'candle', 'accepted', now(), \
         (select jsonb_agg(jsonb_build_object('key', format('EQ:NSE:S%s', lpad(stock::text, 4, '0')))) \
          from generate_series(0, $3 - 1) stock) \
         from generate_series('2024-03-28'::date - ($2 - 1), '2024-03-28'::date, '1 day') day",
    )
    .bind(equity_source())
    .bind(DAYS)
    .bind(STOCKS)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "update source_days set holdings = holdings || jsonb_build_array(jsonb_build_object('key', $2::text)), \
         scanned_at = now() + interval '1 second' \
         where kind = 'candle' and date = '2024-03-28'::date and $1 > 0",
    )
    .bind(DAYS)
    .bind(format!("EQ:NSE:{LAST}"))
    .execute(&pool)
    .await
    .unwrap();
    let held: i64 = sqlx::query_scalar(
        "select sum(jsonb_array_length(holdings)) from source_days where kind = 'candle'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(held, i64::from(DAYS) * i64::from(STOCKS) + 1);
    pool
}

fn serving(addr: std::net::SocketAddr, candles: &Path, url: &str) -> Child {
    Command::new(super::BINARY)
        .env_clear()
        .envs(std::env::vars().filter(|(name, _)| !name.starts_with("SSP_")))
        .env("SSP_FEED_BIND", addr.to_string())
        .env("SSP_REQUIRE_ACCESS", "false")
        .env("SSP_DEV_ACCESS_EMAIL", "memory@test")
        .env("SSP_ARCHIVE_DIR", fixtures().join("archive"))
        .env("SSP_CANDLES_DIR", candles)
        .env("SSP_FEED_DATABASE_URL", url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn until_read(addr: std::net::SocketAddr) {
    let asked =
        format!("/api/feed/v1/days?source=candles&underlying={LAST}&from=2024-03-28&to=2024-03-28");
    let deadline = Instant::now() + WAIT;
    while std::net::TcpStream::connect(addr).is_err() {
        assert!(
            Instant::now() < deadline,
            "the feed never listened on {addr}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    loop {
        let (status, body) = get(addr, &asked);
        if status == 200 && body.contains("\"spot\":true") {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the feed never read the lists: {status} {body}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stock_lists_of_2300_days_load_under_the_ceiling() {
    let (mut maintenance, name, url) = database().await;
    let pool = seeded(&url).await;
    let addr = free_address();
    let candles = fixtures().join("candles/OHLC");
    let mut feed = serving(addr, &candles, &url);
    tokio::task::spawn_blocking(move || until_read(addr))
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
    eprintln!("ssp-feed peak resident: {peak} MiB over {DAYS} lists of {STOCKS} stocks");
    assert!(
        peak <= PEAK_RSS_CEILING_MIB,
        "VmHWM {peak} MiB is over {PEAK_RSS_CEILING_MIB} MiB"
    );
}
