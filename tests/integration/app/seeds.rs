use crate::db::TestDatabase;
use sqlx::PgPool;
use std::collections::BTreeSet;

const NOTE_PREFIX: &str = "indian-market-costs-and-contracts.md §";

fn sessions() -> BTreeSet<String> {
    let mut rows = BTreeSet::new();
    for exchange in ["NSE", "BSE"] {
        rows.insert(format!("{exchange} fo 09:15:00 15:30:00 - 2024-10-01"));
        rows.insert(format!("{exchange} fo 09:15:00 15:40:00 - 2026-08-03"));
        rows.insert(format!(
            "{exchange} fo 09:15:00 15:45:00 15:30:00 2026-12-07"
        ));
    }
    rows.insert("NSE cm 09:15:00 15:30:00 - 2024-10-01".to_string());
    rows.insert("NSE cm 09:15:00 15:15:00 - 2026-08-03".to_string());
    rows.insert("NSE cm 09:15:00 15:30:00 - 2026-12-07".to_string());
    rows
}

fn lots() -> BTreeSet<String> {
    let index_lots = [
        ("NIFTY", 75, "2025-01-02"),
        ("NIFTY", 65, "2026-01-06"),
        ("BANKNIFTY", 35, "2025-07-31"),
        ("BANKNIFTY", 30, "2026-01-27"),
        ("FINNIFTY", 65, "2025-02-27"),
        ("FINNIFTY", 60, "2026-01-27"),
        ("MIDCPNIFTY", 140, "2025-07-31"),
        ("MIDCPNIFTY", 120, "2026-01-27"),
        ("SENSEX", 20, "2025-01-07"),
        ("SENSEX", 25, "2027-01-01"),
        ("BANKEX", 30, "2025-02-01"),
    ];
    let mut rows = BTreeSet::new();
    for kind in ["index_option", "index_future"] {
        for (underlying, lot, first_expiry) in index_lots {
            rows.insert(format!("{underlying} {kind} {lot} {first_expiry}"));
        }
    }
    rows
}

const CHARGES_ON_BOTH_EXCHANGES: [&str; 32] = [
    "index_option stt sell premium_turnover 1000000 - 2024-10-01",
    "index_option stt sell premium_turnover 1500000 - 2026-04-01",
    "index_future stt sell turnover 200000 - 2024-10-01",
    "index_future stt sell turnover 500000 - 2026-04-01",
    "stock_future stt sell turnover 200000 - 2024-10-01",
    "stock_future stt sell turnover 500000 - 2026-04-01",
    "equity_intraday stt sell turnover 250000 - 2024-10-01",
    "equity_delivery stt both turnover 1000000 - 2024-10-01",
    "index_option stt_on_exercise buy settlement_value 1250000 - 2024-10-01",
    "index_option stt_on_exercise buy settlement_value 1500000 - 2026-04-01",
    "index_option sebi_fee both premium_turnover 1000 - 2019-04-01",
    "index_future sebi_fee both turnover 1000 - 2019-04-01",
    "stock_future sebi_fee both turnover 1000 - 2019-04-01",
    "equity_intraday sebi_fee both turnover 1000 - 2019-04-01",
    "equity_delivery sebi_fee both turnover 1000 - 2019-04-01",
    "index_option stamp_duty buy premium_turnover 30000 - 2020-07-01",
    "index_future stamp_duty buy turnover 20000 - 2020-07-01",
    "stock_future stamp_duty buy turnover 20000 - 2020-07-01",
    "equity_intraday stamp_duty buy turnover 30000 - 2020-07-01",
    "equity_delivery stamp_duty buy turnover 150000 - 2020-07-01",
    "index_option gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
    "index_future gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
    "stock_future gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
    "equity_intraday gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
    "equity_delivery gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
    "stock_option stt sell premium_turnover 1000000 - 2024-10-01",
    "stock_option stt sell premium_turnover 1500000 - 2026-04-01",
    "stock_option stt_on_exercise buy settlement_value 1250000 - 2024-10-01",
    "stock_option stt_on_exercise buy settlement_value 1500000 - 2026-04-01",
    "stock_option sebi_fee both premium_turnover 1000 - 2019-04-01",
    "stock_option stamp_duty buy premium_turnover 30000 - 2020-07-01",
    "stock_option gst both charges 180000000 brokerage,exchange_txn,sebi_fee,ipft,clearing 2024-10-01",
];

const CHARGES_ON_NSE: [&str; 24] = [
    "index_option exchange_txn both premium_turnover 350300 - 2024-10-01",
    "index_option ipft both premium_turnover 5000 - 2024-10-01",
    "index_option exchange_txn both premium_turnover 355299 - 2026-03-01",
    "index_option ipft both premium_turnover 1 - 2026-03-01",
    "index_future exchange_txn both turnover 17300 - 2024-10-01",
    "index_future ipft both turnover 1000 - 2024-10-01",
    "index_future exchange_txn both turnover 18299 - 2026-03-01",
    "index_future ipft both turnover 1 - 2026-03-01",
    "stock_future exchange_txn both turnover 17300 - 2024-10-01",
    "stock_future ipft both turnover 1000 - 2024-10-01",
    "stock_future exchange_txn both turnover 18299 - 2026-03-01",
    "stock_future ipft both turnover 1 - 2026-03-01",
    "equity_intraday exchange_txn both turnover 29700 - 2024-10-01",
    "equity_intraday ipft both turnover 1000 - 2024-10-01",
    "equity_intraday exchange_txn both turnover 30699 - 2026-03-01",
    "equity_intraday ipft both turnover 1 - 2026-03-01",
    "equity_delivery exchange_txn both turnover 29700 - 2024-10-01",
    "equity_delivery ipft both turnover 1000 - 2024-10-01",
    "equity_delivery exchange_txn both turnover 30699 - 2026-03-01",
    "equity_delivery ipft both turnover 1 - 2026-03-01",
    "stock_option exchange_txn both premium_turnover 350300 - 2024-10-01",
    "stock_option ipft both premium_turnover 5000 - 2024-10-01",
    "stock_option exchange_txn both premium_turnover 355299 - 2026-03-01",
    "stock_option ipft both premium_turnover 1 - 2026-03-01",
];

const CHARGES_ON_BSE: [&str; 6] = [
    "index_option exchange_txn both premium_turnover 325000 - 2024-10-01",
    "index_future exchange_txn both turnover 0 - 2024-10-01",
    "stock_future exchange_txn both turnover 0 - 2024-10-01",
    "equity_intraday exchange_txn both turnover 37500 - 2022-12-01",
    "equity_delivery exchange_txn both turnover 37500 - 2022-12-01",
    "stock_option exchange_txn both premium_turnover 50000 - 2024-10-01",
];

fn charges() -> BTreeSet<String> {
    let mut rows = BTreeSet::new();
    for exchange in ["NSE", "BSE"] {
        for row in CHARGES_ON_BOTH_EXCHANGES {
            rows.insert(format!("{exchange} {row}"));
        }
    }
    rows.extend(CHARGES_ON_NSE.iter().map(|row| format!("NSE {row}")));
    rows.extend(CHARGES_ON_BSE.iter().map(|row| format!("BSE {row}")));
    rows
}

async fn texts(pool: &PgPool, sql: &'static str) -> BTreeSet<String> {
    let rows: Vec<String> = sqlx::query_scalar(sql).fetch_all(pool).await.unwrap();
    let count = rows.len();
    let set: BTreeSet<String> = rows.into_iter().collect();
    assert_eq!(set.len(), count, "duplicate rows from {sql}");
    set
}

#[tokio::test]
async fn the_seed_tables_hold_exactly_the_data_model_rows() {
    let (database, pool) = TestDatabase::migrated().await;
    let found_sessions = texts(
        &pool,
        "select concat_ws(' ', exchange, segment, open::text, close::text,
                          coalesce(expiring_index_close::text, '-'), effective_from::text)
         from market_sessions",
    )
    .await;
    let found_lots = texts(
        &pool,
        "select concat_ws(' ', underlying, instrument_kind, lot_size::text, first_expiry::text)
         from lot_sizes",
    )
    .await;
    let found_charges = texts(
        &pool,
        "select concat_ws(' ', exchange, instrument_kind, component, side, basis, rate_ppb::text,
                          coalesce(array_to_string(applies_to, ','), '-'), effective_from::text)
         from charge_rates",
    )
    .await;
    assert_eq!(found_sessions, sessions());
    assert_eq!(found_lots, lots());
    assert_eq!(found_charges, charges());
    assert_eq!(
        (found_sessions.len(), found_lots.len(), found_charges.len()),
        (9, 22, 94)
    );
    database.drop(Some(pool)).await;
}

const PROVENANCE: [(&str, &str); 3] = [
    (
        "market_sessions",
        "select verified, verified_by is null, verified_at is null, source, note
         from market_sessions",
    ),
    (
        "lot_sizes",
        "select verified, verified_by is null, verified_at is null, source, note from lot_sizes",
    ),
    (
        "charge_rates",
        "select verified, verified_by is null, verified_at is null, source, note from charge_rates",
    ),
];

#[tokio::test]
async fn every_seeded_row_is_unverified_and_cites_its_source() {
    let (database, pool) = TestDatabase::migrated().await;
    for (table, sql) in PROVENANCE {
        let rows: Vec<(bool, bool, bool, String, String)> =
            sqlx::query_as(sql).fetch_all(&pool).await.unwrap();
        assert!(!rows.is_empty(), "{table}");
        for (verified, no_verifier, no_time, source, note) in rows {
            assert!(!verified && no_verifier && no_time, "{table}: {note}");
            assert!(!source.trim().is_empty(), "{table}: {note}");
            assert!(note.starts_with(NOTE_PREFIX), "{table}: {note}");
        }
    }
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn nothing_else_is_seeded() {
    let (database, pool) = TestDatabase::migrated().await;
    let counts: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from brokerage_plans), (select count(*) from risk_free_rates),
                (select count(*) from exchange_holidays), (select count(*) from market_events),
                (select count(*) from settings), (select count(*) from users)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (0, 0, 0, 0, 0, 0));
    let lots: (i64, i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from lot_files), (select count(*) from lot_days),
                (select count(*) from special_sessions), (select count(*) from market_event_spans)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(lots, (0, 0, 0, 0));
    let versions: Vec<i64> =
        sqlx::query_scalar("select version from _sqlx_migrations where success order by version")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        versions,
        [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18
        ]
    );
    database.drop(Some(pool)).await;
}

async fn nse_option_rates_on(pool: &PgPool, date: &str) -> Vec<(String, String, i64)> {
    sqlx::query_as(
        "select distinct on (component, side) component, side, rate_ppb from charge_rates
         where exchange = 'NSE' and instrument_kind = 'index_option' and effective_from <= $1::date
         order by component, side, effective_from desc",
    )
    .bind(date)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn rate(rates: &[(String, String, i64)], component: &str, side: &str) -> i128 {
    rates
        .iter()
        .find(|(c, s, _)| c == component && s == side)
        .map(|(_, _, ppb)| i128::from(*ppb))
        .unwrap_or_else(|| panic!("no {component} {side} row in force"))
}

fn example_a_charges_e18(rates: &[(String, String, i64)]) -> i128 {
    let sold: i128 = 650_000;
    let bought: i128 = 520_000;
    let brokerage_nano: i128 = 2 * 2_000 * 1_000_000_000;
    let stt = rate(rates, "stt", "sell") * sold;
    let exchange_txn = rate(rates, "exchange_txn", "both") * (sold + bought);
    let ipft = rate(rates, "ipft", "both") * (sold + bought);
    let sebi_fee = rate(rates, "sebi_fee", "both") * (sold + bought);
    let stamp_duty = rate(rates, "stamp_duty", "buy") * bought;
    let gst_e18 = rate(rates, "gst", "both") * (brokerage_nano + exchange_txn + sebi_fee + ipft);
    (stt + exchange_txn + ipft + sebi_fee + stamp_duty + brokerage_nano) * 1_000_000_000 + gst_e18
}

#[tokio::test]
async fn the_seeds_reproduce_the_reference_worked_example() {
    let (database, pool) = TestDatabase::migrated().await;
    let rates = nse_option_rates_on(&pool, "2026-10-29").await;
    assert_eq!(rate(&rates, "stt", "sell"), 1_500_000);
    assert_eq!(rate(&rates, "exchange_txn", "both"), 355_299);
    assert_eq!(rate(&rates, "ipft", "both"), 1);
    assert_eq!(rate(&rates, "sebi_fee", "both"), 1_000);
    assert_eq!(rate(&rates, "stamp_duty", "buy"), 30_000);
    assert_eq!(rate(&rates, "gst", "both"), 180_000_000);
    let total_e18 = example_a_charges_e18(&rates);
    assert_eq!(total_e18 % 1_000_000_000, 0);
    assert_eq!(total_e18 / 1_000_000_000, 6_202_507_780_000);
    let paise_rounded_up = (total_e18 + 999_999_999_999_999_999) / 1_000_000_000_000_000_000;
    assert_eq!(paise_rounded_up, 6_203);
    let before_the_stt_change = nse_option_rates_on(&pool, "2026-03-15").await;
    assert_eq!(rate(&before_the_stt_change, "stt", "sell"), 1_000_000);
    assert_eq!(
        example_a_charges_e18(&before_the_stt_change) / 1_000_000_000,
        5_877_507_780_000
    );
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
async fn a_stock_option_pays_an_index_option_s_rates_on_nse_and_500_a_crore_on_bse() {
    let (database, pool) = TestDatabase::migrated().await;
    let nse_index = option_rates(&pool, "NSE", "index_option").await;
    assert_eq!(option_rates(&pool, "NSE", "stock_option").await, nse_index);
    let bse_index = option_rates(&pool, "BSE", "index_option").await;
    let bse_stock = option_rates(&pool, "BSE", "stock_option").await;
    let txn = "exchange_txn both premium_turnover";
    let differs: Vec<&String> = bse_index.symmetric_difference(&bse_stock).collect();
    assert_eq!(
        differs,
        [
            &format!("{txn} 325000 2024-10-01"),
            &format!("{txn} 50000 2024-10-01")
        ]
    );
    database.drop(Some(pool)).await;
}
