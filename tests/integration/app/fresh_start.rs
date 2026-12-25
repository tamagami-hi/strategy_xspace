use crate::db::TestDatabase;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};

const SEED: &str = include_str!("../../fixtures/fresh_start/seed.sql");
const FRESH_START: i64 = 24;
const CHECK_VIOLATION: &str = "23514";
const GONE: [&str; 6] = [
    "analyses",
    "holdouts",
    "run_adjustments",
    "runs",
    "shares",
    "sweeps",
];
const MIXED: [&str; 2] = ["jobs", "notifications"];
const KEPT: [&str; 27] = [
    "audit_events",
    "brokerage_plans",
    "charge_rates",
    "exchange_holidays",
    "family_trial_counts",
    "freeze_quantities",
    "full_weekend_sessions",
    "login_attempts",
    "lot_days",
    "lot_files",
    "lot_rises_put_away",
    "lot_sizes",
    "market_event_spans",
    "market_events",
    "market_sessions",
    "mcp_clients",
    "risk_free_rates",
    "sessions",
    "settings",
    "source_days",
    "special_sessions",
    "stock_splits",
    "strategies",
    "strategy_versions",
    "tick_sizes",
    "trial_ledger",
    "users",
];
const KEPT_JOBS: [&str; 4] = ["lot_refresh", "market_scan", "rate_import", "transcode"];

async fn count(pool: &PgPool, table: &str) -> i64 {
    sqlx::query_scalar(AssertSqlSafe(format!("select count(*) from {table}")))
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn rows(pool: &PgPool, table: &str) -> Vec<String> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "select row_to_json(t)::text from {table} t order by 1"
    )))
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn fresh_start_rows(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("select detail from audit_events where action = 'fresh_start' order by id")
        .fetch_all(pool)
        .await
        .unwrap()
}

async fn seeded_before_the_fresh_start() -> (TestDatabase, PgPool) {
    let (database, pool) = TestDatabase::migrated().await;
    sqlx::raw_sql("alter table jobs drop constraint jobs_kind_check")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("delete from _sqlx_migrations where version = $1")
        .bind(FRESH_START)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(SEED).execute(&pool).await.unwrap();
    (database, pool)
}

#[tokio::test]
async fn the_fresh_start_removes_results_and_keeps_the_rest() {
    let (database, pool) = seeded_before_the_fresh_start().await;
    for table in GONE.iter().chain(&MIXED).chain(&KEPT) {
        assert!(count(&pool, table).await > 0, "{table} was not seeded");
    }
    let mut kept = Vec::new();
    for table in KEPT {
        kept.push(count(&pool, table).await);
    }
    let ledger = rows(&pool, "trial_ledger").await;
    let families = rows(&pool, "family_trial_counts").await;
    let again = ssp_app::db::connect_and_migrate(&database.url)
        .await
        .unwrap();
    for table in GONE {
        assert_eq!(count(&again, table).await, 0, "{table}");
    }
    for (table, before) in KEPT.iter().zip(kept) {
        let added = i64::from(*table == "audit_events");
        assert_eq!(count(&again, table).await, before + added, "{table}");
    }
    assert_eq!(rows(&again, "trial_ledger").await, ledger);
    assert_eq!(rows(&again, "family_trial_counts").await, families);
    let kinds: Vec<String> = sqlx::query_scalar("select distinct kind from jobs order by kind")
        .fetch_all(&again)
        .await
        .unwrap();
    assert_eq!(kinds, KEPT_JOBS);
    assert_eq!(count(&again, "jobs").await, 16);
    let subjects: Vec<String> =
        sqlx::query_scalar("select distinct subject_kind from notifications")
            .fetch_all(&again)
            .await
            .unwrap();
    assert_eq!(subjects, ["strategy"]);
    let counts = json!({
        "runs": 2, "sweeps": 1, "run_adjustments": 1, "shares": 1, "holdouts": 1,
        "analyses": 1, "notifications": 2, "jobs": 24,
    });
    assert_eq!(fresh_start_rows(&again).await, [counts]);
    let storage: Vec<(String, bool)> =
        sqlx::query_as("select storage_bytes::text, storage_known from user_storage")
            .fetch_all(&again)
            .await
            .unwrap();
    assert!(!storage.is_empty());
    assert!(
        storage.iter().all(|row| *row == ("0".to_string(), true)),
        "{storage:?}"
    );
    let refused = sqlx::query(
        "insert into jobs (id, kind, target, status) values (gen_random_uuid(), 'registry_check', '{}', 'queued')",
    )
    .execute(&again)
    .await
    .unwrap_err();
    let code = refused.as_database_error().and_then(|error| error.code());
    assert_eq!(code.as_deref(), Some(CHECK_VIOLATION));
    again.close().await;
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_new_database_gets_no_fresh_start_row() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(fresh_start_rows(&pool).await, Vec::<Value>::new());
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn every_table_is_classified() {
    let (database, pool) = TestDatabase::migrated().await;
    let tables: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables
         where table_schema = 'public' and table_type = 'BASE TABLE' and table_name <> '_sqlx_migrations'
         order by 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut classified: Vec<&str> = GONE.iter().chain(&MIXED).chain(&KEPT).copied().collect();
    classified.sort_unstable();
    assert_eq!(tables, classified);
    assert!(KEPT.contains(&"trial_ledger") && KEPT.contains(&"family_trial_counts"));
    database.drop(Some(pool)).await;
}
