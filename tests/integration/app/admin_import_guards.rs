use super::*;
use crate::archive::fixtures;
use crate::store_jobs::settled;
use ssp_app::clock::Clock;
use time::Duration;
use time::macros::datetime;

fn envelope(reply: &Reply) {
    assert!(
        reply.headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("application/json")
    );
    assert!(reply.body["error"]["code"].is_string());
    assert!(reply.body["error"]["message"].is_string());
}

async fn imports(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from audit_events where action = 'lot_sizes_imported'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_one_mib_boundary_and_invalid_utf8_use_json_errors_and_write_nothing() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let mut bytes = file(&[HEADER, STOCKS, BAJAJ_AUTO]).into_bytes();
    bytes.resize(1024 * 1024, b'\n');
    let at_limit = upload_bytes(&app, &admin, bytes.clone()).await;
    assert_eq!(at_limit.status, 200, "{}", at_limit.text);
    let before = stock_rows(&app).await;
    bytes.push(b'\n');
    let too_large = upload_bytes(&app, &admin, bytes).await;
    assert_eq!(
        code(&too_large),
        (413, Some("too_large")),
        "{}",
        too_large.text
    );
    envelope(&too_large);
    let binary = upload_bytes(&app, &admin, vec![0xff, 0xfe]).await;
    assert_eq!(
        code(&binary),
        (400, Some("validation_failed")),
        "{}",
        binary.text
    );
    envelope(&binary);
    assert_eq!(stock_rows(&app).await, before);
    assert_eq!(imports(&app).await, 1);
    app.stop().await;
}

#[tokio::test]
async fn access_sessions_admin_and_both_csrf_failures_are_checked_before_the_csv() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    let no_access = Auth {
        email: None,
        ..admin.clone()
    };
    let mut wrong_csrf = admin.clone();
    wrong_csrf.csrf = user.csrf.clone();
    let callers = [
        (no_access, 401, "access_required"),
        (Auth::email("admin@example.com"), 401, "session_expired"),
        (user, 403, "forbidden"),
        (admin.without_csrf(), 403, "csrf"),
        (wrong_csrf, 403, "csrf"),
    ];
    for (auth, status, error) in callers {
        let reply = upload_bytes(&app, &auth, vec![0xff]).await;
        assert_eq!(code(&reply), (status, Some(error)), "{}", reply.text);
        envelope(&reply);
    }
    assert!(stock_rows(&app).await.is_empty());
    assert_eq!(imports(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn success_rebuilds_the_catalogue_and_matching_verified_rows_are_not_changed() {
    let archive = fixtures();
    let app = TestApp::start_at(
        datetime!(2026-10-30 10:00 +05:30),
        &[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))],
    )
    .await;
    settled(&app).await;
    let admin = app.admin().await;
    let path = "/api/v1/market/underlyings";
    let before = app.call(Method::GET, path, &admin, None).await;
    assert_eq!(before.status, 200, "{}", before.text);
    app.clock.advance(Duration::minutes(1));
    let entered = upload(&app, &admin, file(&[HEADER, STOCKS, APOLLOHOSP])).await;
    assert_eq!(entered.status, 200, "{}", entered.text);
    let rebuilt = app.call(Method::GET, path, &admin, None).await;
    assert_eq!(
        rebuilt.body["as_of_ts"],
        app.clock.now().unix_timestamp() * 1000
    );
    assert_ne!(rebuilt.body["as_of_ts"], before.body["as_of_ts"]);
    let id: i64 = sqlx::query_scalar(
        "select id from lot_sizes where underlying = 'APOLLOHOSP' and first_expiry = '2026-11-01'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let verified = app
        .call(
            Method::POST,
            &format!("/api/v1/admin/lot-sizes/{id}/verify"),
            &admin,
            None,
        )
        .await;
    assert_eq!(verified.status, 200, "{}", verified.text);
    let rows = stock_rows(&app).await;
    assert!(rows[0].3);
    let again = upload(&app, &admin, file(&[HEADER, STOCKS, APOLLOHOSP])).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["unchanged"], 3);
    assert_eq!(stock_rows(&app).await, rows);
    let revised = APOLLOHOSP.replacen("125        ,125", "125        ,100", 1);
    app.clock.advance(Duration::minutes(1));
    let failed = upload(&app, &admin, file(&[HEADER, STOCKS, BAJAJ_AUTO, &revised])).await;
    assert_eq!(code(&failed), (409, Some("conflict")), "{}", failed.text);
    envelope(&failed);
    assert_eq!(stock_rows(&app).await, rows);
    assert_eq!(imports(&app).await, 2);
    let after = app.call(Method::GET, path, &admin, None).await;
    assert_eq!(after.body["as_of_ts"], rebuilt.body["as_of_ts"]);
    app.stop().await;
}

#[tokio::test]
async fn concurrent_files_with_different_lots_never_commit_a_mixture_or_two_audits() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let revised = APOLLOHOSP.replacen("125        ,125", "125        ,100", 1);
    let original = file(&[HEADER, STOCKS, BAJAJ_AUTO, APOLLOHOSP]);
    let changed = file(&[HEADER, STOCKS, &revised, BAJAJ_AUTO]);
    let (first, second) = tokio::join!(
        upload(&app, &admin, original),
        upload(&app, &admin, changed)
    );
    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [200, 409], "{}; {}", first.text, second.text);
    let expected = if first.status == 200 { 125 } else { 100 };
    let rows = stock_rows(&app).await;
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[1].2, expected);
    assert_eq!(imports(&app).await, 1);
    app.stop().await;
}

#[tokio::test]
async fn an_audit_write_failure_rolls_back_every_stock_lot() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    sqlx::raw_sql(
        "create function refuse_import_audit() returns trigger language plpgsql as $$ \
         begin if new.action = 'lot_sizes_imported' then raise exception 'test audit failure'; \
         end if; return new; end $$; \
         create trigger refuse_import_audit before insert on audit_events \
         for each row execute function refuse_import_audit()",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let reply = upload(
        &app,
        &admin,
        file(&[HEADER, STOCKS, BAJAJ_AUTO, APOLLOHOSP]),
    )
    .await;
    assert_eq!(code(&reply), (500, Some("internal")), "{}", reply.text);
    envelope(&reply);
    assert_eq!(reply.body["error"]["message"], "internal error");
    assert!(reply.body["error"]["request_id"].is_string());
    assert!(stock_rows(&app).await.is_empty());
    assert_eq!(imports(&app).await, 0);
    app.stop().await;
}
