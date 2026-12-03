use super::{REPLAYS, registered};
use crate::app::{Auth, Reply, TestApp};
use crate::archive::fixtures;
use crate::builder::registry_checks_done;
use crate::hold::switch_hold;
use reqwest::Method;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::macros::datetime;

const IN_THE_SESSION: OffsetDateTime = datetime!(2026-11-02 10:00:00 +05:30);
const DAY: &str = "2026-10-29";

fn stocks_archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples/matrix-runs/regular")
}

async fn held_from_the_start(archive: &Path) -> (TestApp, Auth) {
    let root = archive.to_str().unwrap();
    let app = TestApp::start_held(IN_THE_SESSION, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    assert_eq!(registry_checks_done(&app).await, 0, "registered already");
    (app, ann)
}

fn awaiting(reply: &Reply, watched: &str) {
    assert_eq!(reply.status, 409, "{}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "awaiting_registration", "{}", reply.text);
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains(watched) && message.contains(DAY),
        "{message}"
    );
}

async fn open(app: &TestApp, auth: &Auth, body: &Value) -> Reply {
    app.call(Method::POST, REPLAYS, auth, Some(body.clone()))
        .await
}

#[tokio::test]
async fn an_index_day_not_yet_registered_is_refused_with_why_and_opens_once_it_is() {
    let (app, ann) = held_from_the_start(&fixtures()).await;
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    awaiting(&open(&app, &ann, &body).await, "NIFTY");
    let path = format!("/api/v1/market/chain?underlying=NIFTY&date={DAY}&time=10:00:00");
    awaiting(&app.call(Method::GET, &path, &ann, None).await, "NIFTY");
    switch_hold(&app.pool, false).await;
    registered(&app).await;
    let opened = open(&app, &ann, &body).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    app.stop().await;
}

#[tokio::test]
async fn a_stocks_day_not_yet_registered_is_refused_with_why_and_opens_once_it_is() {
    let (app, ann) = held_from_the_start(&stocks_archive()).await;
    let body = json!({"date": DAY, "underlying": "M&M"});
    awaiting(&open(&app, &ann, &body).await, "M&M");
    switch_hold(&app.pool, false).await;
    registered(&app).await;
    let opened = open(&app, &ann, &body).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    app.stop().await;
}
