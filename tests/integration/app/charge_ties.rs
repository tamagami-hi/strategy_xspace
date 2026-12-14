use crate::app::{Auth, TestApp};
use crate::db::TestDatabase;
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;

const CHARGES: &str = "/api/v1/admin/charges";

fn stt(side: &str, basis: &str) -> Value {
    json!({"exchange": "NSE", "instrument_kind": "index_option", "component": "stt",
           "side": side, "basis": basis, "rate_pct": "0.2", "effective_from": "2027-04-01"})
}

async fn entered(app: &TestApp, admin: &Auth, body: Value) -> (u16, Value) {
    let reply = app.call(Method::POST, CHARGES, admin, Some(body)).await;
    (reply.status, reply.body)
}

#[tokio::test]
async fn a_charge_row_that_would_share_a_fill_s_date_with_another_is_refused() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (status, sell) = entered(&app, &admin, stt("sell", "premium_turnover")).await;
    assert_eq!(status, 201, "{sell}");
    for overlapping in [stt("both", "premium_turnover"), stt("sell", "turnover")] {
        let (status, body) = entered(&app, &admin, overlapping.clone()).await;
        assert_eq!(
            (status, body["error"]["code"].as_str()),
            (409, Some("conflict")),
            "{overlapping}: {body}"
        );
    }
    let (status, buy) = entered(&app, &admin, stt("buy", "premium_turnover")).await;
    assert_eq!(
        status, 201,
        "a buy row shares no fill with a sell row: {buy}"
    );
    let path = format!("{CHARGES}/{}", buy["id"]);
    let changed = app
        .call(
            Method::PATCH,
            &path,
            &admin,
            Some(stt("both", "premium_turnover")),
        )
        .await;
    assert_eq!(changed.status, 409, "{}", changed.text);
    let again = app
        .call(Method::PATCH, &path, &admin, Some(stt("buy", "turnover")))
        .await;
    assert_eq!(again.status, 200, "a row may change itself: {}", again.text);
    app.stop().await;
}

async fn ties(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "select count(*) from charge_rates where component = 'stt' and effective_from = '2027-04-01'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn rows_that_already_share_a_date_never_stop_the_migration() {
    let (database, pool) = TestDatabase::migrated().await;
    for undone in [
        "drop trigger charge_rates_one_in_force on charge_rates",
        "drop function charge_rates_refuse_a_second_in_force()",
        "drop function charge_rates_basis_group(text)",
    ] {
        sqlx::query(undone).execute(&pool).await.unwrap();
    }
    sqlx::query("delete from _sqlx_migrations where version = 20")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, \
         effective_from, source, note) values \
         ('NSE', 'index_option', 'stt', 'sell', 'premium_turnover', 1, '2027-04-01', 'test', ''), \
         ('NSE', 'index_option', 'stt', 'both', 'premium_turnover', 2, '2027-04-01', 'test', '')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let migrated = ssp_app::db::connect_and_migrate(&database.url).await;
    assert!(migrated.is_ok(), "{:?}", migrated.as_ref().err());
    migrated.unwrap().close().await;
    assert_eq!(ties(&pool).await, 2);
    database.drop(Some(pool)).await;
}
