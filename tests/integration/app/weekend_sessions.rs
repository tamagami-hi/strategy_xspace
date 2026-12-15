use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_core::exchange::Exchange;
use ssp_core::tables::{DayKind, HolidayRow};
use time::macros::date;

const WEEKEND: &str = "/api/v1/admin/weekend-sessions";
const HOLIDAYS: &str = "/api/v1/admin/holidays";

async fn post(app: &TestApp, auth: &Auth, path: &str, body: Value) -> Reply {
    app.call(Method::POST, path, auth, Some(body)).await
}

async fn audited(app: &TestApp, action: &str) -> Vec<Value> {
    sqlx::query_scalar("select detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

fn budget(exchange: &str) -> Value {
    json!({"date": "2025-02-01", "exchange": exchange, "description": "Union Budget",
        "source": "NSE circular"})
}

#[tokio::test]
async fn a_full_weekend_session_is_entered_listed_loaded_and_removed_with_its_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let entered = post(&app, &admin, WEEKEND, budget("NSE")).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(entered.body["date"], "2025-02-01");
    assert_eq!(entered.body["entered_by"]["username"], "admin");
    let again = post(&app, &admin, WEEKEND, budget("NSE")).await;
    assert_eq!(again.status, 409);
    let republic = json!({"date": "2025-01-26", "exchange": "NSE", "description": "Republic Day",
        "source": "NSE circular"});
    assert_eq!(post(&app, &admin, HOLIDAYS, republic).await.status, 201);
    let loaded = tables::holidays(&app.pool).await.unwrap();
    assert_eq!(
        loaded,
        [
            HolidayRow {
                date: date!(2025 - 01 - 26),
                exchange: Exchange::Nse,
                kind: DayKind::Holiday,
            },
            HolidayRow {
                date: date!(2025 - 02 - 01),
                exchange: Exchange::Nse,
                kind: DayKind::FullSession,
            },
        ]
    );
    let listed = app.call(Method::GET, WEEKEND, &admin, None).await;
    assert_eq!(listed.body["items"].as_array().unwrap().len(), 1);
    let one = format!("{WEEKEND}/{}", entered.body["id"]);
    assert_eq!(
        app.call(Method::DELETE, &one, &admin, None).await.status,
        204
    );
    assert_eq!(
        app.call(Method::DELETE, &one, &admin, None).await.status,
        404
    );
    assert_eq!(
        audited(&app, "weekend_session_entered").await,
        [json!({"date": "2025-02-01", "exchange": "NSE"})]
    );
    assert_eq!(audited(&app, "weekend_session_removed").await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn a_weekday_or_a_weekend_holiday_is_refused_as_a_full_weekend_session() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let friday =
        json!({"date": "2025-01-31", "exchange": "BSE", "description": "x", "source": "y"});
    let refused = post(&app, &admin, WEEKEND, friday).await;
    assert_eq!(refused.status, 400);
    assert_eq!(refused.body["error"]["details"][0]["path"], "date");
    let saturday_off = json!({"date": "2025-02-01", "exchange": "BSE", "description": "x",
        "source": "y"});
    assert_eq!(post(&app, &admin, HOLIDAYS, saturday_off).await.status, 201);
    let clash = post(&app, &admin, WEEKEND, budget("BSE")).await;
    assert_eq!(clash.status, 409);
    assert_eq!(post(&app, &admin, WEEKEND, budget("NSE")).await.status, 201);
    let nse_off = json!({"date": "2025-02-01", "exchange": "NSE", "description": "x",
        "source": "y"});
    assert_eq!(post(&app, &admin, HOLIDAYS, nse_off).await.status, 409);
    app.stop().await;
}
