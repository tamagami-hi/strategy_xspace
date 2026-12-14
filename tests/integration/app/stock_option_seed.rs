use crate::db::TestDatabase;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::admin::stock_seed::seed;
use ssp_app::db::settings::{self, STOCK_OPTION_ROWS};
use std::collections::BTreeSet;
use time::macros::datetime;

const NOTE_PREFIX: &str = "indian-market-costs-and-contracts.md §";

const ON_BOTH_EXCHANGES: [&str; 7] = [
    "stt sell premium_turnover 1000000 - 2024-10-01",
    "stt sell premium_turnover 1500000 - 2026-04-01",
    "stt both settlement_value 1000000 - 2018-07-01",
    "sebi_fee both premium_turnover 1000 - 2019-04-01",
    "stamp_duty buy premium_turnover 30000 - 2020-07-01",
    "stamp_duty buy settlement_value 150000 - 2020-07-01",
    "gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
];

const ON_NSE: [&str; 4] = [
    "exchange_txn both premium_turnover 350300 - 2024-10-01",
    "ipft both premium_turnover 5000 - 2024-10-01",
    "exchange_txn both premium_turnover 355299 - 2026-03-01",
    "ipft both premium_turnover 1 - 2026-03-01",
];

const ON_BSE: [&str; 1] = ["exchange_txn both premium_turnover 50000 - 2024-10-01"];

fn seeded_rows() -> BTreeSet<String> {
    let mut rows = BTreeSet::new();
    for exchange in ["NSE", "BSE"] {
        rows.extend(
            ON_BOTH_EXCHANGES
                .iter()
                .map(|row| format!("{exchange} {row}")),
        );
    }
    rows.extend(ON_NSE.iter().map(|row| format!("NSE {row}")));
    rows.extend(ON_BSE.iter().map(|row| format!("BSE {row}")));
    rows
}

async fn stock_option_rows(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select concat_ws(' ', exchange, component, side, basis, rate_ppb::text,
                          coalesce(array_to_string(applies_to, ','), '-'), effective_from::text)
         from charge_rates where instrument_kind = 'stock_option'",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn setting(pool: &PgPool) -> Option<Value> {
    sqlx::query_scalar("select value from settings where key = $1")
        .bind(STOCK_OPTION_ROWS)
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_seed_step_enters_the_stock_option_rows_once_and_marks_its_setting() {
    let (database, pool) = TestDatabase::migrated().await;
    assert!(!settings::stock_option_rows_seeded(&pool).await.unwrap());
    let now = datetime!(2026-12-14 16:00:00 UTC);
    let expected = seeded_rows();
    assert_eq!(seed(&pool, now).await.unwrap(), Some(expected.len() as u64));
    let rows = stock_option_rows(&pool).await;
    assert_eq!(rows.len(), expected.len());
    assert_eq!(rows.into_iter().collect::<BTreeSet<_>>(), expected);
    assert_eq!(setting(&pool).await, Some(json!(true)));
    assert!(settings::stock_option_rows_seeded(&pool).await.unwrap());
    let audited: Vec<Value> =
        sqlx::query_scalar("select detail from audit_events where action = $1")
            .bind("stock_option_rows_seeded")
            .fetch_all(&pool)
            .await
            .unwrap();
    let detail = json!({ "charge_rates": expected.len(), "stock_future_delivery": 4 });
    assert_eq!(audited, [detail]);
    assert_eq!(seed(&pool, now).await.unwrap(), None);
    assert_eq!(stock_option_rows(&pool).await.len(), expected.len());
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn every_seeded_stock_option_row_is_unverified_and_cites_its_source() {
    let (database, pool) = TestDatabase::migrated().await;
    seed(&pool, datetime!(2026-12-14 16:00:00 UTC))
        .await
        .unwrap();
    let rows: Vec<(bool, String, String)> = sqlx::query_as(
        "select verified, source, note from charge_rates where instrument_kind = 'stock_option'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(!rows.is_empty());
    for (verified, source, note) in rows {
        assert!(!verified, "{note}");
        assert!(!source.trim().is_empty(), "{note}");
        assert!(note.starts_with(NOTE_PREFIX), "{note}");
    }
    database.drop(Some(pool)).await;
}

async fn future_deliveries(pool: &PgPool) -> Vec<(String, String, bool, String, String)> {
    sqlx::query_as(
        "select exchange, concat_ws(' ', component, side, rate_ppb::text, effective_from::text), \
         verified, source, note from charge_rates \
         where instrument_kind = 'stock_future' and basis = 'settlement_value' \
         order by exchange, component",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_seed_step_enters_a_stock_future_s_delivery_rows_unverified_naming_their_sources() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(future_deliveries(&pool).await, []);
    seed(&pool, datetime!(2026-12-14 16:00:00 UTC))
        .await
        .unwrap();
    let rows = future_deliveries(&pool).await;
    let expected = [
        ("BSE", "stamp_duty buy 150000 2020-07-01"),
        ("BSE", "stt both 1000000 2018-07-01"),
        ("NSE", "stamp_duty buy 150000 2020-07-01"),
        ("NSE", "stt both 1000000 2018-07-01"),
    ];
    let found: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.0.as_str(), row.1.as_str()))
        .collect();
    assert_eq!(found, expected);
    for (_, _, verified, source, note) in &rows {
        assert!(!verified, "{note}");
        assert!(!source.trim().is_empty(), "{note}");
        assert!(note.starts_with(NOTE_PREFIX), "{note}");
        assert!(note.contains("stock future held to expiry"), "{note}");
    }
    database.drop(Some(pool)).await;
}

async fn option_rates(pool: &PgPool, exchange: &str, kind: &str) -> BTreeSet<String> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select concat_ws(' ', component, side, basis, rate_ppb::text, effective_from::text)
         from charge_rates where exchange = $1 and instrument_kind = $2",
    )
    .bind(exchange)
    .bind(kind)
    .fetch_all(pool)
    .await
    .unwrap();
    rows.into_iter().collect()
}

#[tokio::test]
async fn a_seeded_stock_option_pays_an_index_option_s_trade_rates_and_delivery_rates_at_expiry() {
    let (database, pool) = TestDatabase::migrated().await;
    seed(&pool, datetime!(2026-12-14 16:00:00 UTC))
        .await
        .unwrap();
    let exercise = "stt_on_exercise buy settlement_value";
    let delivery = [
        "stt both settlement_value 1000000 2018-07-01".to_string(),
        "stamp_duty buy settlement_value 150000 2020-07-01".to_string(),
    ];
    let nse_index = option_rates(&pool, "NSE", "index_option").await;
    let nse_stock = option_rates(&pool, "NSE", "stock_option").await;
    let mut expected = vec![
        format!("{exercise} 1250000 2024-10-01"),
        format!("{exercise} 1500000 2026-04-01"),
    ];
    expected.extend(delivery.iter().cloned());
    expected.sort();
    let differs: Vec<String> = nse_index
        .symmetric_difference(&nse_stock)
        .cloned()
        .collect();
    assert_eq!(differs, expected);
    assert!(delivery.iter().all(|row| nse_stock.contains(row)));
    let bse_index = option_rates(&pool, "BSE", "index_option").await;
    let bse_stock = option_rates(&pool, "BSE", "stock_option").await;
    let txn = "exchange_txn both premium_turnover";
    expected.push(format!("{txn} 325000 2024-10-01"));
    expected.push(format!("{txn} 50000 2024-10-01"));
    expected.sort();
    let differs: Vec<String> = bse_index
        .symmetric_difference(&bse_stock)
        .cloned()
        .collect();
    assert_eq!(differs, expected);
    database.drop(Some(pool)).await;
}
