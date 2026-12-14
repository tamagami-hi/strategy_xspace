use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::admin::stock_seed::seed;
use ssp_app::clock::Clock;

const IMPORT: &str = "/api/v1/admin/lot-sizes/import";
const HEADER: &str = "UNDERLYING                          ,SYMBOL    ,NOV-26     ,DEC-26     ,JAN-27     ,MAR-27     ";
const NIFTY: &str = "NIFTY 50                            ,NIFTY     ,65         ,65         ,65         ,65         ";
const STOCKS: &str = "Derivatives on Individual Securities,Symbol    ,NOV-26     ,DEC-26     ,JAN-27     ,           ";
const BAJAJ_AUTO: &str = "BAJAJ AUTO LIMITED                  ,BAJAJ-AUTO,75         ,75         ,75         ,           ";
const APOLLOHOSP: &str = "APOLLO HOSPITALS ENTER. L           ,APOLLOHOSP,125        ,125        ,75         ,           ";

fn file(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\r\n")).collect()
}

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

async fn upload(app: &TestApp, auth: &Auth, text: String) -> Reply {
    upload_bytes(app, auth, text.into_bytes()).await
}

async fn upload_bytes(app: &TestApp, auth: &Auth, bytes: Vec<u8>) -> Reply {
    let mut request = reqwest::Client::new()
        .post(app.url(IMPORT))
        .header("content-type", "text/csv")
        .body(bytes);
    if let Some(email) = &auth.email {
        request = request.header("cf-access-jwt-assertion", app.token(email));
    }
    if let Some(cookie) = &auth.cookie {
        request = request.header("cookie", format!("ssp_session={cookie}"));
    }
    if let Some(csrf) = &auth.csrf {
        request = request.header("x-ssp-csrf", csrf);
    }
    app.send(request).await
}

type StockRow = (String, String, i32, bool, String, String);

async fn rows_of(app: &TestApp, kind: &str) -> Vec<StockRow> {
    sqlx::query_as(
        "select underlying, first_expiry::text, lot_size, verified, source, note from lot_sizes \
         where instrument_kind = $1 order by underlying, first_expiry",
    )
    .bind(kind)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn stock_rows(app: &TestApp) -> Vec<StockRow> {
    rows_of(app, "stock_future").await
}

#[tokio::test]
async fn nse_lot_file_enters_each_stock_lot_by_contract_month_unverified() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let indices_before: i64 = sqlx::query_scalar("select count(*) from lot_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let reply = upload(
        &app,
        &admin,
        file(&[HEADER, NIFTY, STOCKS, BAJAJ_AUTO, APOLLOHOSP]),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(
        reply.body,
        json!({"symbols": 2, "months": ["NOV-26", "DEC-26", "JAN-27"], "inserted": 6,
               "unchanged": 0, "index_rows_left": 1})
    );
    let source = "NSE fo_mktlots.csv, imported by admin".to_string();
    let row = |symbol: &str, expiry: &str, lot: i32, month: &str| {
        (
            symbol.to_string(),
            expiry.to_string(),
            lot,
            false,
            source.clone(),
            month.to_string(),
        )
    };
    assert_eq!(
        stock_rows(&app).await,
        [
            row("APOLLOHOSP", "2026-11-01", 125, "NOV-26"),
            row("APOLLOHOSP", "2026-12-01", 125, "DEC-26"),
            row("APOLLOHOSP", "2027-01-01", 75, "JAN-27"),
            row("BAJAJ-AUTO", "2026-11-01", 75, "NOV-26"),
            row("BAJAJ-AUTO", "2026-12-01", 75, "DEC-26"),
            row("BAJAJ-AUTO", "2027-01-01", 75, "JAN-27"),
        ]
    );
    let total: i64 = sqlx::query_scalar("select count(*) from lot_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(total, indices_before + 6);
    assert!(rows_of(&app, "stock_option").await.is_empty());
    let again = upload(
        &app,
        &admin,
        file(&[HEADER, NIFTY, STOCKS, BAJAJ_AUTO, APOLLOHOSP]),
    )
    .await;
    assert_eq!(
        (
            again.body["inserted"].as_i64(),
            again.body["unchanged"].as_i64()
        ),
        (Some(0), Some(6))
    );
    let events: Vec<Option<Value>> = sqlx::query_scalar(
        "select detail from audit_events where action = 'lot_sizes_imported' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].as_ref().unwrap()["inserted"], 6);
    app.stop().await;
}

#[path = "admin_import_guards.rs"]
mod guards;

#[tokio::test]
async fn after_the_seed_step_a_stock_s_lot_stands_for_its_options_too() {
    let app = TestApp::start().await;
    seed(&app.pool, app.clock.now()).await.unwrap();
    let admin = app.admin().await;
    let reply = upload(
        &app,
        &admin,
        file(&[HEADER, STOCKS, BAJAJ_AUTO, APOLLOHOSP]),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["symbols"], 2);
    assert_eq!(reply.body["inserted"], 12);
    let futures = stock_rows(&app).await;
    assert_eq!(futures.len(), 6);
    assert_eq!(rows_of(&app, "stock_option").await, futures);
    let revised = APOLLOHOSP.replacen("125        ,125", "125        ,100", 1);
    let refused = upload(&app, &admin, file(&[HEADER, STOCKS, &revised])).await;
    assert_eq!(code(&refused), (409, Some("conflict")), "{}", refused.text);
    let kinds: Vec<&Value> = refused.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|conflict| &conflict["instrument_kind"])
        .collect();
    assert_eq!(kinds, [&json!("stock_future"), &json!("stock_option")]);
    app.stop().await;
}

#[tokio::test]
async fn a_lot_the_table_holds_otherwise_refuses_the_whole_file_and_names_it() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let first = upload(&app, &admin, file(&[HEADER, STOCKS, APOLLOHOSP])).await;
    assert_eq!(first.status, 200, "{}", first.text);
    let revised = APOLLOHOSP.replacen("125        ,125", "125        ,100", 1);
    let refused = upload(&app, &admin, file(&[HEADER, STOCKS, BAJAJ_AUTO, &revised])).await;
    assert_eq!(code(&refused), (409, Some("conflict")), "{}", refused.text);
    assert_eq!(
        refused.body["error"]["details"],
        json!([{"underlying": "APOLLOHOSP", "instrument_kind": "stock_future",
                "first_expiry": "2026-12-01", "lot_size": 125, "file_lot_size": 100}])
    );
    let symbols: Vec<String> = stock_rows(&app)
        .await
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(symbols, ["APOLLOHOSP", "APOLLOHOSP", "APOLLOHOSP"]);
    app.stop().await;
}

#[tokio::test]
async fn a_file_that_is_not_the_lot_file_is_refused_and_a_user_may_not_import() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for (text, needle) in [
        (
            "symbol,lot\nRELIANCE,500\n".to_string(),
            "not NSE's fo_mktlots.csv",
        ),
        (
            file(&[HEADER, NIFTY]),
            "Derivatives on Individual Securities",
        ),
        (file(&[HEADER, STOCKS, "HALF LTD,HALF,12.5"]), "line 3"),
    ] {
        let reply = upload(&app, &admin, text).await;
        assert_eq!(
            code(&reply),
            (400, Some("validation_failed")),
            "{}",
            reply.text
        );
        let message = reply.body["error"]["message"].as_str().unwrap();
        assert!(message.contains(needle), "{message}");
    }
    let binary = upload(
        &app,
        &admin,
        String::from_utf8_lossy(&[0xff, 0xfe]).to_string(),
    )
    .await;
    assert_eq!(code(&binary).0, 400);
    assert!(stock_rows(&app).await.is_empty());
    let user = app.user(&admin, "teammate").await;
    let forbidden = upload(&app, &user, file(&[HEADER, STOCKS, BAJAJ_AUTO])).await;
    assert_eq!(code(&forbidden), (403, Some("forbidden")));
    let without_csrf = upload(
        &app,
        &admin.without_csrf(),
        file(&[HEADER, STOCKS, BAJAJ_AUTO]),
    )
    .await;
    assert_eq!(code(&without_csrf), (403, Some("csrf")));
    app.stop().await;
}
