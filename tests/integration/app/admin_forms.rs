use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use time::Duration;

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

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn paths(reply: &Reply) -> Vec<&str> {
    reply.body["error"]["details"]
        .as_array()
        .map(|details| details.iter().filter_map(|d| d["path"].as_str()).collect())
        .unwrap_or_default()
}

const RATES: &str = "/api/v1/admin/risk-free-rates";
const HOLIDAYS: &str = "/api/v1/admin/holidays";
const WEEKEND: &str = "/api/v1/admin/weekend-sessions";
const PLANS: &str = "/api/v1/admin/brokerage-plans";

#[tokio::test]
async fn the_admin_enters_a_rate_from_a_date_and_a_second_row_for_that_date_is_a_conflict() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let entered = post(
        &app,
        &admin,
        RATES,
        json!({"effective_from": "2026-06-06", "rate_pct": "5.50"}),
    )
    .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(entered.body["rate_pct"], "5.50");
    assert_eq!(entered.body["rate_ppb"], 55_000_000);
    assert_eq!(entered.body["entered_by"]["username"], "admin");
    assert_eq!(
        entered.body["entered_ts"],
        app.clock.now().unix_timestamp() * 1000
    );
    let again = post(
        &app,
        &admin,
        RATES,
        json!({"effective_from": "2026-06-06", "rate_pct": "5.25"}),
    )
    .await;
    assert_eq!(code(&again), (409, Some("conflict")));
    let later = json!({"effective_from": "2026-10-01", "rate_pct": "5.25", "note": "policy"});
    assert_eq!(post(&app, &admin, RATES, later).await.status, 201);
    let listed = app.call(Method::GET, RATES, &admin, None).await;
    let dates: Vec<&str> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["effective_from"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-10-01", "2026-06-06"]);
    let bad = post(
        &app,
        &admin,
        RATES,
        json!({"effective_from": "6 June", "rate_pct": "5.5000000001"}),
    )
    .await;
    assert_eq!(code(&bad), (400, Some("validation_failed")));
    assert_eq!(paths(&bad), ["effective_from", "rate_pct"]);
    assert_eq!(audited(&app, "risk_free_rate_entered").await.len(), 2);
    app.stop().await;
}

#[tokio::test]
async fn a_correction_needs_a_note_and_is_audited_with_both_values() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let entered = post(
        &app,
        &admin,
        RATES,
        json!({"effective_from": "2026-06-06", "rate_pct": "5.50"}),
    )
    .await;
    let path = format!("{RATES}/{}", entered.body["id"]);
    let silent = app
        .call(
            Method::PATCH,
            &path,
            &admin,
            Some(json!({"rate_pct": "5.25", "note": " "})),
        )
        .await;
    assert_eq!(code(&silent), (400, Some("validation_failed")));
    assert_eq!(paths(&silent), ["note"]);
    let body = json!({"rate_pct": "5.25", "note": "typed 5.50 by mistake"});
    let corrected = app
        .call(Method::PATCH, &path, &admin, Some(body.clone()))
        .await;
    assert_eq!(corrected.status, 200, "{}", corrected.text);
    assert_eq!(corrected.body["rate_ppb"], 52_500_000);
    assert_eq!(corrected.body["note"], "typed 5.50 by mistake");
    assert_eq!(
        audited(&app, "risk_free_rate_corrected").await,
        [json!({"from_ppb": 55_000_000, "to_ppb": 52_500_000, "note": "typed 5.50 by mistake"})]
    );
    let nowhere = format!("{RATES}/999999");
    assert_eq!(
        app.call(Method::PATCH, &nowhere, &admin, Some(body))
            .await
            .status,
        404
    );
    app.stop().await;
}

#[tokio::test]
async fn the_admins_reminder_is_due_with_no_rate_and_eight_days_after_the_last_entry() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.user(&admin, "teammate").await;
    let reminders = |who: &'static str| {
        let app = &app;
        async move {
            let auth = match who {
                "admin" => app.admin().await,
                _ => {
                    let email = "teammate@example.com";
                    app.login("teammate", "teammate's own password", email)
                        .await
                }
            };
            let me = app.call(Method::GET, "/api/v1/auth/me", &auth, None).await;
            assert_eq!(me.status, 200, "{}", me.text);
            me.body["reminders"].clone()
        }
    };
    let none_yet = json!([{"kind": "risk_free_rate_stale", "last_entered_ts": null,
        "last_fetched_ts": null, "in_force": null}]);
    assert_eq!(reminders("admin").await, none_yet);
    assert_eq!(reminders("user").await, json!([]));
    let entered_ts = app.clock.now().unix_timestamp() * 1000;
    let rate = json!({"effective_from": "2026-10-30", "rate_pct": "5.50"});
    let id = post(&app, &admin, RATES, rate).await.body["id"].clone();
    assert_eq!(reminders("admin").await, json!([]));
    app.clock.advance(Duration::days(8));
    assert_eq!(reminders("admin").await, json!([]));
    app.clock.advance(Duration::seconds(1));
    let held = json!({"id": id, "effective_from": "2026-10-30", "rate_ppb": 55_000_000});
    let due = json!([{"kind": "risk_free_rate_stale", "last_entered_ts": entered_ts,
        "last_fetched_ts": null, "in_force": held}]);
    assert_eq!(reminders("admin").await, due);
    assert_eq!(reminders("user").await, json!([]));
    let again = app.admin().await;
    let rate = json!({"effective_from": "2026-11-07", "rate_pct": "5.50"});
    assert_eq!(post(&app, &again, RATES, rate).await.status, 201);
    assert_eq!(reminders("admin").await, json!([]));
    app.stop().await;
}

#[tokio::test]
async fn holidays_are_entered_listed_and_removed_with_their_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let diwali = json!({"date": "2026-11-09", "exchange": "NSE", "description": "Diwali", "source": "NSE circular"});
    let entered = post(&app, &admin, HOLIDAYS, diwali.clone()).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(entered.body["entered_by"]["username"], "admin");
    assert_eq!(
        code(&post(&app, &admin, HOLIDAYS, diwali).await),
        (409, Some("conflict"))
    );
    let bse = json!({"date": "2026-11-09", "exchange": "BSE", "description": "Diwali", "source": "BSE notice"});
    assert_eq!(post(&app, &admin, HOLIDAYS, bse).await.status, 201);
    let odd = json!({"date": "2026-11-31", "exchange": "MCX", "description": "", "source": "x"});
    let refused = post(&app, &admin, HOLIDAYS, odd).await;
    assert_eq!(paths(&refused), ["date", "exchange", "description"]);
    let listed = app.call(Method::GET, HOLIDAYS, &admin, None).await;
    let exchanges: Vec<&str> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["exchange"].as_str().unwrap())
        .collect();
    assert_eq!(exchanges, ["BSE", "NSE"]);
    let one = format!("{HOLIDAYS}/{}", entered.body["id"]);
    assert_eq!(
        app.call(Method::DELETE, &one, &admin, None).await.status,
        204
    );
    assert_eq!(
        app.call(Method::DELETE, &one, &admin, None).await.status,
        404
    );
    assert_eq!(
        audited(&app, "holiday_removed").await,
        [json!({"date": "2026-11-09", "exchange": "NSE"})]
    );
    assert_eq!(audited(&app, "holiday_entered").await.len(), 2);
    app.stop().await;
}

#[tokio::test]
async fn brokerage_plans_are_entered_checked_verified_and_changed() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let flat = json!({"name": "flat 20", "instrument_kind": "index_option", "per_order_paise": 2000,
                      "pct": "0.03", "cap_paise": 2000, "effective_from": "2026-01-01"});
    let entered = post(&app, &admin, PLANS, flat.clone()).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    assert_eq!(
        (
            entered.body["pct"].as_str(),
            entered.body["pct_ppb"].as_i64()
        ),
        (Some("0.03"), Some(300_000))
    );
    assert_eq!(entered.body["source"], "entered by admin");
    assert_eq!(entered.body["verified"], false);
    assert_eq!(
        code(&post(&app, &admin, PLANS, flat.clone()).await),
        (409, Some("conflict"))
    );
    let empty = json!({"name": "none", "instrument_kind": "options", "per_order_paise": -1,
                       "effective_from": "2026-01-01"});
    let refused = post(&app, &admin, PLANS, empty).await;
    assert_eq!(paths(&refused), ["instrument_kind", "per_order_paise"]);
    let neither =
        json!({"name": "none", "instrument_kind": "index_option", "effective_from": "2026-01-01"});
    assert_eq!(
        paths(&post(&app, &admin, PLANS, neither).await),
        ["per_order_paise"]
    );
    let mut free = flat.clone();
    free["name"] = json!("free by mistake");
    free["pct"] = json!("0.00");
    free["cap_paise"] = json!(0);
    assert_eq!(
        paths(&post(&app, &admin, PLANS, free.clone()).await),
        ["pct", "cap_paise"]
    );
    free["per_order_paise"] = Value::Null;
    free["cap_paise"] = Value::Null;
    assert_eq!(post(&app, &admin, PLANS, free).await.status, 201);
    let id = entered.body["id"].as_i64().unwrap();
    let verified = post(&app, &admin, &format!("{PLANS}/{id}/verify"), json!({})).await;
    assert_eq!(verified.status, 200);
    assert_eq!(verified.body["verified"], true);
    let by: Option<String> = sqlx::query_scalar(
        "select u.username from brokerage_plans p join users u on u.id = p.verified_by where p.id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(by.as_deref(), Some("admin"));
    let mut cheaper = flat;
    cheaper["per_order_paise"] = json!(1500);
    let changed = app
        .call(
            Method::PATCH,
            &format!("{PLANS}/{id}"),
            &admin,
            Some(cheaper),
        )
        .await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    assert_eq!(changed.body["per_order_paise"], 1500);
    assert_eq!(changed.body["verified"], false);
    assert_eq!(
        post(&app, &admin, &format!("{PLANS}/999999/verify"), json!({}))
            .await
            .status,
        404
    );
    for (action, times) in [
        ("brokerage_plan_entered", 2),
        ("brokerage_plan_verified", 1),
        ("brokerage_plan_changed", 1),
    ] {
        assert_eq!(audited(&app, action).await.len(), times, "{action}");
    }
    app.stop().await;
}

#[tokio::test]
async fn every_admin_form_route_is_forbidden_to_a_user() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    for (method, path) in [
        (Method::GET, RATES.to_string()),
        (Method::POST, RATES.to_string()),
        (Method::PATCH, format!("{RATES}/1")),
        (Method::GET, HOLIDAYS.to_string()),
        (Method::POST, HOLIDAYS.to_string()),
        (Method::DELETE, format!("{HOLIDAYS}/1")),
        (Method::GET, WEEKEND.to_string()),
        (Method::POST, WEEKEND.to_string()),
        (Method::DELETE, format!("{WEEKEND}/1")),
        (Method::GET, PLANS.to_string()),
        (Method::POST, PLANS.to_string()),
        (Method::PATCH, format!("{PLANS}/1")),
        (Method::POST, format!("{PLANS}/1/verify")),
    ] {
        let reply = app
            .call(method.clone(), &path, &user, Some(json!({})))
            .await;
        assert_eq!(code(&reply), (403, Some("forbidden")), "{method} {path}");
    }
    app.stop().await;
}
