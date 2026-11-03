use super::*;
use ssp_app::jobs::queue::{self, Kind};

#[tokio::test]
async fn every_new_route_requires_access_session_admin_and_mutations_require_matching_csrf() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    let mut wrong_csrf = admin.clone();
    wrong_csrf.csrf = user.csrf.clone();
    let no_access = Auth {
        email: None,
        ..admin.clone()
    };
    for (method, path, body) in [
        (Method::GET, SETTINGS, None),
        (
            Method::PUT,
            "/api/v1/admin/settings/max_builder_jobs",
            Some(json!({"value": 1})),
        ),
        (Method::GET, "/api/v1/admin/market-events", None),
        (Method::POST, "/api/v1/admin/market-events", Some(json!({}))),
        (Method::DELETE, "/api/v1/admin/market-events/1", None),
    ] {
        for (auth, status, error) in [
            (&no_access, 401, "access_required"),
            (&Auth::email("admin@example.com"), 401, "session_expired"),
            (&user, 403, "forbidden"),
        ] {
            let reply = app.call(method.clone(), path, auth, body.clone()).await;
            assert_eq!(
                code(&reply),
                (status, Some(error)),
                "{method} {path}: {}",
                reply.text
            );
            assert!(
                reply.headers["content-type"]
                    .to_str()
                    .unwrap()
                    .starts_with("application/json")
            );
            assert!(reply.body["error"]["message"].is_string());
        }
        if method != Method::GET {
            for auth in [&admin.without_csrf(), &wrong_csrf] {
                let reply = app.call(method.clone(), path, auth, body.clone()).await;
                assert_eq!(
                    code(&reply),
                    (403, Some("csrf")),
                    "{method} {path}: {}",
                    reply.text
                );
            }
        }
    }
    assert!(audits(&app).await.is_empty());
    let count: i64 = sqlx::query_scalar("select count(*) from market_events")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    app.stop().await;
}

#[tokio::test]
async fn concurrent_paired_limit_changes_never_commit_an_inconsistent_pair() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (global, user) = tokio::join!(
        put(&app, &admin, "max_builder_jobs", json!(1)),
        put(&app, &admin, "max_jobs_per_user", json!(2))
    );
    let mut statuses = [global.status, user.status];
    statuses.sort();
    assert_eq!(statuses, [200, 400], "{}; {}", global.text, user.text);
    let stored = rows(&app).await;
    let value = |key: &str| {
        stored
            .iter()
            .find(|row| row.0 == key)
            .unwrap()
            .1
            .as_i64()
            .unwrap()
    };
    assert!(value("max_jobs_per_user") <= value("max_builder_jobs"));
    assert_eq!(audits(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn audit_failure_rolls_back_a_setting_change_and_its_metadata() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let before = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(before.status, 200, "{}", before.text);
    sqlx::raw_sql(
        "create function refuse_setting_audit() returns trigger language plpgsql as $$ begin \
        if new.action = 'setting_changed' then raise exception 'test audit failure'; end if; \
        return new; end $$; create trigger refuse_setting_audit before insert on audit_events \
        for each row execute function refuse_setting_audit()",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let failed = put(&app, &admin, "max_builder_jobs", json!(1)).await;
    assert_eq!(code(&failed), (500, Some("internal")), "{}", failed.text);
    assert_eq!(failed.body["error"]["message"], "internal error");
    assert!(failed.body["error"]["request_id"].is_string());
    let after = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(after.body, before.body);
    assert!(audits(&app).await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn lower_limits_block_future_claims_but_do_not_cancel_running_analyses() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let mut connection = app.pool.acquire().await.unwrap();
    for _ in 0..3 {
        queue::enqueue(
            &mut connection,
            None,
            Kind::Analysis,
            &json!({}),
            app.clock.now(),
        )
        .await
        .unwrap();
    }
    drop(connection);
    let first = queue::claim(&app.pool, &[Kind::Analysis], "first", app.clock.now())
        .await
        .unwrap()
        .unwrap();
    let second = queue::claim(&app.pool, &[Kind::Analysis], "second", app.clock.now())
        .await
        .unwrap()
        .unwrap();
    let reply = put(&app, &admin, "max_analysis_jobs", json!(1)).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert!(
        queue::claim(&app.pool, &[Kind::Analysis], "third", app.clock.now())
            .await
            .unwrap()
            .is_none()
    );
    let mut connection = app.pool.acquire().await.unwrap();
    queue::finish(
        &mut connection,
        first.id,
        "first",
        "done",
        None,
        None,
        app.clock.now(),
    )
    .await
    .unwrap();
    drop(connection);
    assert!(
        queue::claim(&app.pool, &[Kind::Analysis], "third", app.clock.now())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        queue::by_id(&app.pool, second.id)
            .await
            .unwrap()
            .unwrap()
            .status,
        "claimed"
    );
    let mut connection = app.pool.acquire().await.unwrap();
    queue::finish(
        &mut connection,
        second.id,
        "second",
        "done",
        None,
        None,
        app.clock.now(),
    )
    .await
    .unwrap();
    drop(connection);
    assert!(
        queue::claim(&app.pool, &[Kind::Analysis], "third", app.clock.now())
            .await
            .unwrap()
            .is_some()
    );
    app.stop().await;
}

#[tokio::test]
async fn extra_operational_seeds_never_overwrite_admin_values_or_their_metadata() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    assert_eq!(
        put(&app, &admin, "max_trials_per_sweep", json!(123))
            .await
            .status,
        200
    );
    assert_eq!(
        put(&app, &admin, "default_user_quota_bytes", json!(4096))
            .await
            .status,
        200
    );
    let before = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(before.status, 200, "{}", before.text);
    let seeded = ssp_app::db::settings::seed_admin_settings(&app.pool, 1, 5000)
        .await
        .unwrap();
    assert_eq!(
        seeded, 0,
        "existing rows belong to the admin, not the environment"
    );
    let after = app.call(Method::GET, SETTINGS, &admin, None).await;
    assert_eq!(after.body, before.body);
    assert_eq!(audits(&app).await.len(), 2);
    app.stop().await;
}
