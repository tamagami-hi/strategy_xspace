use crate::app::TestApp;
use crate::limits::support::{Ready, adjustment, finished, send, work};
use crate::market_read_margin::finished_with;
use crate::runs::run_body;
use crate::span_days::SpanDays;
use reqwest::Method;
use serde_json::Value;
use sqlx::PgPool;
use std::path::Path;
use uuid::Uuid;

const REFUSE: &str = "create function refuse_margin() returns trigger language plpgsql as \
    $$ begin raise exception 'the margin row is refused for this test'; end $$";
const ON_MARGINS: &str = "create trigger refuse_margin before insert on analyses for each row \
    when (new.kind = 'margin') execute function refuse_margin()";

async fn refuse_margins(pool: &PgPool) {
    for statement in [REFUSE, ON_MARGINS] {
        sqlx::query(statement).execute(pool).await.unwrap();
    }
}

async fn kinds_of(pool: &PgPool, run: Uuid, adjustment: Option<Uuid>) -> Vec<String> {
    sqlx::query_scalar(
        "select kind from analyses where subject_ids = array[$1] \
         and adjustment_id is not distinct from $2 order by kind",
    )
    .bind(run)
    .bind(adjustment)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn listed_kinds(ready: &Ready) -> Vec<String> {
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}", ready.run);
    let detail = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(detail.body["status"], "done", "{}", detail.text);
    let analyses = detail.body["analyses"].as_array().unwrap();
    analyses
        .iter()
        .map(|each| each["kind"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn a_margin_that_cannot_be_registered_leaves_the_run_done_with_its_full_analysis() {
    let span = SpanDays::new();
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples");
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_SPAN_DIR", span.path().to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    refuse_margins(&app.pool).await;
    let work = work(app).await;
    let body = run_body(work.strategy, "2026-10-26", "2026-10-28");
    let ready = finished(work, body).await;
    assert_eq!(
        kinds_of(&ready.work.app.pool, ready.run, None).await,
        ["attribution", "full"]
    );
    assert_eq!(listed_kinds(&ready).await, ["full", "attribution"]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_whose_margin_cannot_be_registered_is_still_made_with_its_analysis() {
    let span = SpanDays::new();
    let ready = finished_with(Some(&span)).await;
    refuse_margins(&ready.work.app.pool).await;
    let applied = send(adjustment(&ready, &ready.work.owner, 1)).await;
    assert_eq!(applied.status, 201, "{}", applied.text);
    let made: Uuid = applied.body["adjustment_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let pool = &ready.work.app.pool;
    assert_eq!(
        kinds_of(pool, ready.run, Some(made)).await,
        ["attribution", "full"]
    );
    assert_ne!(applied.body["analysis_id"], Value::Null, "{}", applied.text);
    ready.work.app.stop().await;
}
