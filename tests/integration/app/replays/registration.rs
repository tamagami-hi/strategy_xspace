use super::{REPLAYS, registered};
use crate::app::{Auth, Reply, TestApp};
use crate::archive::{archive_copy, fixtures};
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

fn refused(reply: &Reply, code: &str) -> String {
    assert_eq!(reply.status, 409, "{}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], code, "{}", reply.text);
    error["message"].as_str().unwrap().to_string()
}

fn awaiting(reply: &Reply, watched: &str) {
    let message = refused(reply, "awaiting_registration");
    assert!(
        message.contains(watched) && message.contains(DAY),
        "{message}"
    );
}

fn unread(reply: &Reply) {
    let message = refused(reply, "registry_unread");
    assert!(message.contains("registry"), "{message}");
}

async fn open(app: &TestApp, auth: &Auth, body: &Value) -> Reply {
    app.call(Method::POST, REPLAYS, auth, Some(body.clone()))
        .await
}

#[tokio::test]
async fn before_the_first_registry_check_an_index_day_is_refused_as_unread_and_opens_after() {
    let (app, ann) = held_from_the_start(&fixtures()).await;
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    unread(&open(&app, &ann, &body).await);
    let path = format!("/api/v1/market/chain?underlying=NIFTY&date={DAY}&time=10:00:00");
    unread(&app.call(Method::GET, &path, &ann, None).await);
    switch_hold(&app.pool, false).await;
    registered(&app).await;
    let opened = open(&app, &ann, &body).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    app.stop().await;
}

#[tokio::test]
async fn before_the_first_registry_check_a_stocks_day_is_refused_as_unread_and_opens_after() {
    let (app, ann) = held_from_the_start(&stocks_archive()).await;
    let body = json!({"date": DAY, "underlying": "M&M"});
    unread(&open(&app, &ann, &body).await);
    switch_hold(&app.pool, false).await;
    registered(&app).await;
    let opened = open(&app, &ann, &body).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    app.stop().await;
}

#[tokio::test]
async fn a_day_that_lands_after_the_registry_check_is_refused_until_one_registers_it() {
    let archive = archive_copy();
    let landed = archive
        .path()
        .join("INDICES/NIFTY")
        .join(format!("{DAY}.bin.zst"));
    std::fs::remove_file(&landed).unwrap();
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_at(IN_THE_SESSION, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    registered(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    switch_hold(&app.pool, true).await;
    std::fs::copy(
        fixtures()
            .join("INDICES/NIFTY")
            .join(format!("{DAY}.bin.zst")),
        &landed,
    )
    .unwrap();
    let body = json!({"date": DAY, "underlying": "NIFTY"});
    awaiting(&open(&app, &ann, &body).await, "NIFTY");
    let path = format!("/api/v1/market/chain?underlying=NIFTY&date={DAY}&time=10:00:00");
    awaiting(&app.call(Method::GET, &path, &ann, None).await, "NIFTY");
    let other = json!({"date": "2026-08-27", "underlying": "NIFTY"});
    assert_eq!(open(&app, &ann, &other).await.status, 201);
    app.stop().await;
}
