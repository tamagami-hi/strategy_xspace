use crate::app::TestApp;
use crate::db::TestDatabase;
use reqwest::Method;
use serde_json::json;

const CHECK_VIOLATION: &str = "23514";

async fn insert(pool: &sqlx::PgPool, sql: &'static str, kind: &str) -> Result<(), String> {
    sqlx::query(sql)
        .bind(kind)
        .execute(pool)
        .await
        .map(drop)
        .map_err(|error| {
            let database = error.as_database_error().unwrap();
            database.code().unwrap().to_string()
        })
}

const LOT_SIZE: &str =
    "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, note)
     values ('RELIANCE', $1, 500, '2026-12-29', 'test', 'test')";
const LOT_DAY: &str =
    "insert into lot_days (day, source, underlying, instrument_kind, expiry, lot_size,
                           file_name, file_sha256)
     values ('2026-12-11', 'dhan', 'RELIANCE', $1, '2026-12-29', 500, 'master.csv', 'ab')";
const CHARGE: &str = "insert into charge_rates (exchange, instrument_kind, component, side, basis,
                               rate_ppb, effective_from, source, note)
     values ('NSE', $1, 'clearing', 'both', 'premium_turnover', 1, '2027-01-01', 'test', 'test')";

#[tokio::test]
async fn the_kind_tables_take_a_stock_option_and_still_refuse_a_kind_they_do_not_know() {
    let (database, pool) = TestDatabase::migrated().await;
    for sql in [LOT_SIZE, LOT_DAY, CHARGE] {
        assert_eq!(insert(&pool, sql, "stock_option").await, Ok(()), "{sql}");
        let refused = insert(&pool, sql, "stock_options").await;
        assert_eq!(refused, Err(CHECK_VIOLATION.to_string()), "{sql}");
    }
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn after_every_migration_no_table_holds_a_stock_option_row() {
    let (database, pool) = TestDatabase::migrated().await;
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from lot_sizes where instrument_kind = 'stock_option'),
                (select count(*) from lot_days where instrument_kind = 'stock_option'),
                (select count(*) from charge_rates where instrument_kind = 'stock_option'),
                (select count(*) from brokerage_plans where instrument_kind = 'stock_option')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (0, 0, 0, 0));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_admin_enters_a_stock_option_s_lot_and_charge_and_the_tables_read_them() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let lot = json!({"underlying": "RELIANCE", "instrument_kind": "stock_option",
                     "lot_size": 500, "first_expiry": "2026-12-29"});
    let entered = app
        .call(Method::POST, "/api/v1/admin/lot-sizes", &admin, Some(lot))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    let charge = json!({"exchange": "BSE", "instrument_kind": "stock_option", "component": "clearing",
                        "side": "both", "basis": "premium_turnover", "rate_pct": "0.0001",
                        "effective_from": "2027-01-01"});
    let entered = app
        .call(Method::POST, "/api/v1/admin/charges", &admin, Some(charge))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    let lots = ssp_app::db::tables::lot_sizes(&app.pool).await.unwrap();
    let kinds: Vec<&str> = lots
        .iter()
        .filter(|row| row.underlying == "RELIANCE")
        .map(|row| row.instrument_kind.name())
        .collect();
    assert_eq!(kinds, ["stock_option"]);
    let charges = ssp_app::db::tables::charges(&app.pool).await.unwrap();
    let stock_options = charges
        .iter()
        .filter(|row| row.instrument_kind.name() == "stock_option")
        .count();
    assert_eq!(stock_options, 1);
    app.stop().await;
}
