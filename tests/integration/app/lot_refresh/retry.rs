use super::*;
use crate::app::Auth;
use ssp_app::jobs::lot_refresh::download;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::AsyncWriteExt;

const ASK: &str = "/api/v1/admin/market/lot-refresh";

async fn scripted(answers: &'static [(StatusCode, &'static str)]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let answer = move || {
        let asked = asked.clone();
        async move {
            let at = asked.fetch_add(1, Ordering::SeqCst);
            answers[at.min(answers.len() - 1)]
        }
    };
    let app = Router::new().route("/master.csv", get(answer));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}/master.csv")
}

async fn cut_off() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let head = "HTTP/1.1 200 OK\r\ncontent-length: 1000000\r\n\r\n";
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(&FILE.as_bytes()[..200]).await.unwrap();
            stream.shutdown().await.unwrap();
        }
    });
    format!("http://{address}/master.csv")
}

async fn after(app: &TestApp, wait: Duration) {
    app.clock.advance(wait);
    tokio::time::sleep(Wait::from_millis(120)).await;
}

async fn ask(app: &TestApp, auth: &Auth) -> Reply {
    app.call(Method::POST, ASK, auth, None).await
}

#[tokio::test]
async fn a_failed_refresh_is_tried_again_after_a_quarter_hour_and_a_success_ends_the_reminder() {
    static ANSWERS: [(StatusCode, &str); 2] = [
        (StatusCode::SERVICE_UNAVAILABLE, "try later"),
        (StatusCode::OK, FILE),
    ];
    let url = scripted(&ANSWERS).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    let (_, status, _) = once_ended(&app, 1).await;
    assert_eq!(status, "failed");
    after(&app, Duration::minutes(14)).await;
    assert_eq!(jobs_of(&app).await.len(), 1);
    after(&app, Duration::minutes(2)).await;
    let (_, status, error) = once_ended(&app, 2).await;
    assert_eq!((status.as_str(), error), ("done", None));
    assert_eq!(dhan_lots(&app).await, 8);
    let kinds = reminders(&app).await;
    assert!(!kinds.to_string().contains("lot_refresh_failed"), "{kinds}");
    no_file_left(&app);
    app.stop().await;
}

#[tokio::test]
async fn a_failing_day_is_tried_every_quarter_hour_after_the_close_too() {
    static ANSWERS: [(StatusCode, &str); 1] = [(StatusCode::SERVICE_UNAVAILABLE, "try later")];
    let url = scripted(&ANSWERS).await;
    let app = app_at(datetime!(2026-10-30 15:00:00 +05:30), &url).await;
    for tries in 1..=6 {
        once_ended(&app, tries).await;
        after(&app, Duration::minutes(16)).await;
    }
    once_ended(&app, 7).await;
    let days: Vec<_> = jobs_of(&app).await.into_iter().map(|job| job.0).collect();
    assert!(
        days.iter()
            .all(|day| day == &json!({"after_close": "2026-10-30"})),
        "{days:?}"
    );
    app.stop().await;
}

#[tokio::test]
async fn a_cancelled_day_is_not_tried_again() {
    static ANSWERS: [(StatusCode, &str); 1] = [(StatusCode::SERVICE_UNAVAILABLE, "try later")];
    let url = scripted(&ANSWERS).await;
    let app = app_at(FRIDAY_EVENING, &url).await;
    once_ended(&app, 1).await;
    sqlx::query("update jobs set status = 'cancelled' where kind = 'lot_refresh'")
        .execute(&app.pool)
        .await
        .unwrap();
    after(&app, Duration::minutes(31)).await;
    assert_eq!(jobs_of(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn a_done_refresh_is_not_tried_again() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    after(&app, Duration::minutes(16)).await;
    assert_eq!(jobs_of(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn the_admin_asks_for_a_refresh_and_it_is_audited() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(START, &url).await;
    let admin = app.admin().await;
    let asked = ask(&app, &admin).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    assert!(asked.body["job_id"].is_string());
    let (target, status, _) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    assert_eq!(target, json!({"after_close": "2026-10-31"}));
    assert_eq!(dhan_lots(&app).await, 8);
    assert_eq!(audited(&app, "lot_refresh_requested").await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_the_day_s_refresh_waits_in_the_session_and_an_ask_is_refused() {
    let url = served(StatusCode::OK, FILE).await;
    let app = held_app_at(FRIDAY_MORNING, &url).await;
    let admin = app.admin().await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    while jobs_of(&app).await.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no refresh was queued"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    let refused = ask(&app, &admin).await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    tokio::time::sleep(Wait::from_millis(150)).await;
    assert_eq!(jobs_of(&app).await[0].1, "queued");
    app.stop().await;
}

#[tokio::test]
async fn with_no_url_the_admin_is_told() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let refused = ask(&app, &admin).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "unconfigured");
    app.stop().await;
}

#[tokio::test]
async fn a_body_cut_off_midway_changes_nothing_and_leaves_no_file() {
    let url = cut_off().await;
    let app = app_at(FRIDAY_NINE, &url).await;
    let (_, status, error) = once_ended(&app, 1).await;
    assert_eq!(status, "failed", "{error:?}");
    assert_eq!(lots(&app).await, SEEDED_LOTS);
    assert_eq!(audited(&app, "lot_refresh_failed").await.len(), 1);
    no_file_left(&app);
    app.stop().await;
}

#[tokio::test]
async fn a_file_past_the_limit_is_stopped_naming_it() {
    let url = served(StatusCode::OK, FILE).await;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("master.csv");
    let refused = download(&url, &path, 100).await.unwrap_err();
    assert!(refused.contains("100 bytes"), "{refused}");
    assert!(download(&url, &path, 1 << 20).await.is_ok());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), FILE);
}
