use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use time::Duration;

const SETTINGS: &str = "/api/v1/admin/settings";

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

async fn put(app: &TestApp, auth: &Auth, key: &str, value: Value) -> Reply {
    app.call(
        Method::PUT,
        &format!("{SETTINGS}/{key}"),
        auth,
        Some(json!({"value": value})),
    )
    .await
}

async fn rows(app: &TestApp) -> Vec<(String, Value)> {
    sqlx::query_as("select key, value from settings order by key")
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn audits(app: &TestApp) -> Vec<(String, Value)> {
    sqlx::query_as(
        "select target_id, detail from audit_events where action = 'setting_changed' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn settings_list_only_known_keys_and_planned_defaults_with_no_invented_quota_or_cache_budget()
{
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let reply = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let values: Vec<_> = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["key"].as_str().unwrap(), item["value"].clone()))
        .collect();
    assert_eq!(
        values,
        [
            ("cache_budget_gib", Value::Null),
            ("default_user_quota_bytes", Value::Null),
            ("market_hours_hold", Value::Null),
            ("max_analysis_jobs", json!(2)),
            ("max_builder_jobs", json!(2)),
            ("max_jobs_per_user", json!(1)),
            ("max_queued_jobs_per_user", json!(50)),
            ("max_replays_per_user", json!(1)),
            ("max_trials_per_sweep", json!(5000)),
            ("mcp_enabled", Value::Null),
            ("mcp_max_clients", Value::Null),
            ("sweep_threads_candles", Value::Null),
            ("sweep_threads_seconds", Value::Null),
        ]
    );
    assert_eq!(reply.body["total"], 13);
    assert!(reply.body["next_cursor"].is_null());
    assert!(
        rows(&app)
            .await
            .iter()
            .all(|(key, _)| key != "cache_budget_gib")
    );
    sqlx::query("insert into settings (key, value) values ('unreviewed_cap', '123')")
        .execute(&app.pool)
        .await
        .unwrap();
    let first = app
        .call(Method::GET, &format!("{SETTINGS}?limit=3"), &admin, None)
        .await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert_eq!(first.body["items"].as_array().unwrap().len(), 3);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let second = app
        .call(
            Method::GET,
            &format!("{SETTINGS}?limit=10&cursor={cursor}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(second.body["items"].as_array().unwrap().len(), 10);
    assert!(second.body["next_cursor"].is_null());
    assert_eq!(second.body["total"], 13);
    for query in ["limit=0", "limit=501", "cursor=bad"] {
        let bad = app
            .call(Method::GET, &format!("{SETTINGS}?{query}"), &admin, None)
            .await;
        assert_eq!(code(&bad), (400, Some("bad_request")), "{}", bad.text);
    }
    let bad = app
        .call(
            Method::GET,
            &format!("/api/v1/admin/market-events?cursor={cursor}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(code(&bad), (400, Some("bad_request")));
    app.stop().await;
}

#[tokio::test]
async fn settings_seed_new_operational_environment_values_without_overwriting_existing_rows() {
    let app = TestApp::start_with(&[
        ("SSP_MAX_REPLAYS_PER_USER", Some("1")),
        ("SSP_MAX_TRIALS_PER_SWEEP", Some("123")),
    ])
    .await;
    let admin = app.admin().await;
    let reply = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let stored = rows(&app).await;
    assert!(stored.contains(&("max_trials_per_sweep".into(), json!(123))));
    assert!(stored.contains(&("max_replays_per_user".into(), json!(1))));
    app.stop().await;
}

#[tokio::test]
async fn each_actual_setting_change_keeps_exact_values_metadata_and_audit_but_a_no_op_changes_nothing()
 {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let changed = put(&app, &admin, "max_builder_jobs", json!(1)).await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    assert_eq!(changed.body["key"], "max_builder_jobs");
    assert_eq!(changed.body["value"], 1);
    assert_eq!(changed.body["updated_by"]["username"], "admin");
    assert_eq!(
        changed.body["updated_ts"],
        app.clock.now().unix_timestamp() * 1000
    );
    app.clock.advance(Duration::minutes(1));
    let again = put(&app, &admin, "max_builder_jobs", json!(1)).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body, changed.body);
    let big = 9_007_199_254_740_993_i64;
    for value in [json!(0), json!(big), Value::Null] {
        let reply = put(&app, &admin, "default_user_quota_bytes", value.clone()).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        assert_eq!(reply.body["value"], value);
    }
    assert_eq!(
        audits(&app).await,
        [
            ("max_builder_jobs".into(), json!({"was": 2, "now": 1})),
            (
                "default_user_quota_bytes".into(),
                json!({"was": null, "now": 0})
            ),
            (
                "default_user_quota_bytes".into(),
                json!({"was": 0, "now": big})
            ),
            (
                "default_user_quota_bytes".into(),
                json!({"was": big, "now": null})
            ),
        ]
    );
    let stored: (Value, String, i64) = sqlx::query_as("select s.value, u.username, (extract(epoch from s.updated_at) * 1000)::bigint \
        from settings s join users u on u.id = s.updated_by where s.key = 'default_user_quota_bytes'")
        .fetch_one(&app.pool).await.unwrap();
    assert_eq!(
        stored,
        (
            Value::Null,
            "admin".into(),
            app.clock.now().unix_timestamp() * 1000
        )
    );
    app.stop().await;
}

#[tokio::test]
async fn invalid_values_unknown_keys_cache_writes_and_resource_violations_leave_settings_and_audits_unchanged()
 {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let before = rows(&app).await;
    for value in [
        Value::Null,
        json!("1"),
        json!(1.0),
        json!(true),
        json!([]),
        json!({}),
        json!(0),
        json!(-1),
        json!(2_147_483_648_i64),
    ] {
        let reply = put(&app, &admin, "max_trials_per_sweep", value).await;
        assert_eq!(
            code(&reply),
            (400, Some("validation_failed")),
            "{}",
            reply.text
        );
        assert_eq!(reply.body["error"]["details"][0]["path"], "value");
    }
    for (key, value) in [
        ("max_builder_jobs", json!(5)),
        ("max_analysis_jobs", json!(3)),
        ("max_replays_per_user", json!(3)),
        ("max_jobs_per_user", json!(5)),
        ("default_user_quota_bytes", json!(-1)),
        ("default_user_quota_bytes", json!(u64::MAX)),
        ("cache_budget_gib", json!(100)),
    ] {
        let reply = put(&app, &admin, key, value).await;
        assert_eq!(
            code(&reply),
            (400, Some("validation_failed")),
            "{}",
            reply.text
        );
    }
    let reply = put(&app, &admin, "unknown", json!(1)).await;
    assert_eq!(code(&reply), (404, Some("not_found")));
    for body in [json!({}), json!({"value": 1, "cap": 2})] {
        let reply = app
            .call(
                Method::PUT,
                &format!("{SETTINGS}/max_builder_jobs"),
                &admin,
                Some(body),
            )
            .await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    assert_eq!(rows(&app).await, before);
    assert!(audits(&app).await.is_empty());
    assert_eq!(
        put(&app, &admin, "max_jobs_per_user", json!(2))
            .await
            .status,
        200
    );
    let reply = put(&app, &admin, "max_builder_jobs", json!(1)).await;
    assert_eq!(
        code(&reply),
        (400, Some("validation_failed")),
        "{}",
        reply.text
    );
    assert_eq!(
        put(&app, &admin, "max_jobs_per_user", json!(1))
            .await
            .status,
        200
    );
    assert_eq!(
        put(&app, &admin, "max_builder_jobs", json!(1)).await.status,
        200
    );
    app.stop().await;
}

#[tokio::test]
async fn the_market_hours_hold_takes_only_true_or_false_and_each_change_is_audited() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for value in [
        Value::Null,
        json!(1),
        json!(0),
        json!("true"),
        json!([]),
        json!({}),
    ] {
        let refused = put(&app, &admin, "market_hours_hold", value.clone()).await;
        assert_eq!(
            code(&refused),
            (400, Some("validation_failed")),
            "{value}: {}",
            refused.text
        );
        assert_eq!(refused.body["error"]["details"][0]["path"], "value");
    }
    assert!(audits(&app).await.is_empty());
    let on = put(&app, &admin, "market_hours_hold", json!(true)).await;
    assert_eq!(on.status, 200, "{}", on.text);
    assert_eq!(on.body["value"], true);
    let off = put(&app, &admin, "market_hours_hold", json!(false)).await;
    assert_eq!(off.status, 200, "{}", off.text);
    assert_eq!(off.body["value"], false);
    assert_eq!(
        audits(&app).await,
        [
            (
                "market_hours_hold".into(),
                json!({"was": null, "now": true})
            ),
            (
                "market_hours_hold".into(),
                json!({"was": true, "now": false})
            ),
        ]
    );
    app.stop().await;
}

#[tokio::test]
async fn the_test_stacks_profile_rows_show_read_only_and_free_its_counts_of_the_live_figure() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let live = put(&app, &admin, "max_builder_jobs", json!(5)).await;
    assert_eq!(
        code(&live),
        (400, Some("validation_failed")),
        "{}",
        live.text
    );
    sqlx::query(
        "insert into settings (key, value) values ('job_room', 'true'), \
         ('builder_job_memory_mib', 'null')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let listed = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    let values: Vec<_> = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["key"].as_str().unwrap(), item["value"].clone()))
        .filter(|(key, _)| !key.starts_with("max_") && !key.contains("quota"))
        .collect();
    assert_eq!(
        values,
        [
            ("builder_job_memory_mib", Value::Null),
            ("cache_budget_gib", Value::Null),
            ("job_room", json!(true)),
            ("market_hours_hold", Value::Null),
            ("mcp_enabled", Value::Null),
            ("mcp_max_clients", Value::Null),
            ("sweep_threads_candles", Value::Null),
            ("sweep_threads_seconds", Value::Null),
        ]
    );
    assert_eq!(listed.body["total"], 15);
    let paged = app
        .call(Method::GET, &format!("{SETTINGS}?limit=1"), &admin, None)
        .await;
    let cursor = paged.body["next_cursor"].as_str().unwrap();
    let rest = app
        .call(
            Method::GET,
            &format!("{SETTINGS}?cursor={cursor}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(rest.status, 200, "{}", rest.text);
    assert_eq!(rest.body["items"].as_array().unwrap().len(), 14);
    for key in ["job_room", "builder_job_memory_mib"] {
        let refused = put(&app, &admin, key, json!(false)).await;
        assert_eq!(code(&refused), (404, Some("not_found")), "{key}");
    }
    for key in ["max_builder_jobs", "max_jobs_per_user"] {
        let freed = put(&app, &admin, key, json!(8)).await;
        assert_eq!(freed.status, 200, "{key}: {}", freed.text);
    }
    app.stop().await;
}

#[path = "admin_settings_guards.rs"]
mod guards;
