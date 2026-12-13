use crate::limits::support::{Ready, ready};
use crate::walk_forward_held::plain_run;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::analysis::seed;
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";

fn asked(first: Uuid, second: Uuid) -> Value {
    json!({"subject_kind": "compare", "subject_ids": [first, second], "kind": "full"})
}

async fn ask(ready: &Ready, body: Value) -> crate::app::Reply {
    let work = &ready.work;
    work.app
        .call(Method::POST, ANALYSES, &work.owner, Some(body))
        .await
}

async fn two_runs(ready: &Ready) -> (Uuid, Uuid) {
    let strategy = ready.work.strategy;
    let other = plain_run(ready, strategy, "2026-10-23", "2026-10-26").await;
    (ready.run, other)
}

async fn compared(ready: &Ready) -> (Uuid, Uuid, Uuid) {
    let (first, second) = two_runs(ready).await;
    let reply = ask(ready, asked(first, second)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["analysis_id"].as_str().unwrap().parse().unwrap();
    (id, first, second)
}

#[derive(sqlx::FromRow)]
struct Row {
    subject_kind: String,
    subject_ids: Vec<Uuid>,
    automatic: bool,
    seed: String,
    output_path: String,
}

#[tokio::test]
async fn two_finished_runs_are_compared_in_a_folder_of_their_own() {
    let ready = ready().await;
    let (id, first, second) = compared(&ready).await;
    let row: Row = sqlx::query_as(
        "select subject_kind, subject_ids, automatic, seed::text as seed, output_path \
         from analyses where id = $1",
    )
    .bind(id)
    .fetch_one(&ready.work.app.pool)
    .await
    .unwrap();
    assert_eq!(row.subject_kind, "compare");
    assert_eq!(row.subject_ids, [first, second]);
    assert!(!row.automatic);
    assert_eq!(row.seed, seed(first, Some(second), "full").to_string());
    let owner = ready.work.owner_id;
    assert_eq!(row.output_path, format!("users/{owner}/analyses/{id}"));
    let work = &ready.work;
    let path = format!("{ANALYSES}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["subject_kind"], "compare");
    assert_eq!(read.body["status"], "queued");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_body_that_is_not_two_finished_base_views_is_refused() {
    let ready = ready().await;
    let (first, second) = two_runs(&ready).await;
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut body = asked(first, second);
        edit(&mut body);
        body
    };
    for (body, status) in [
        (with(&|body| body["subject_ids"] = json!([first])), 400),
        (
            with(&|body| body["subject_ids"] = json!([first, first])),
            400,
        ),
        (
            with(&|body| body["subject_ids"] = json!([first, second, first])),
            400,
        ),
        (
            with(&|body| body["adjustment_id"] = json!(Uuid::now_v7())),
            400,
        ),
        (with(&|body| body["kind"] = json!("regimes")), 400),
        (
            with(&|body| body["subject_ids"] = json!([first, Uuid::now_v7()])),
            404,
        ),
    ] {
        let reply = ask(&ready, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(second)
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
    let unfinished = ask(&ready, asked(first, second)).await;
    assert_eq!(unfinished.status, 409, "{}", unfinished.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn only_the_owner_of_both_runs_asks() {
    let ready = ready().await;
    let (first, second) = two_runs(&ready).await;
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    for caller in [&bob, &work.admin] {
        let body = asked(first, second);
        let reply = work
            .app
            .call(Method::POST, ANALYSES, caller, Some(body))
            .await;
        assert_eq!(reply.status, 404, "{}", reply.text);
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_reader_of_both_runs_reads_the_comparison_and_a_reader_of_one_does_not() {
    let ready = ready().await;
    let (id, first, second) = compared(&ready).await;
    let work = &ready.work;
    let grace = work.app.user(&work.admin, "grace").await;
    let share = async |run: Uuid| {
        let path = format!("/api/v1/runs/{run}/shares");
        let body = json!({"grantee_username": "grace"});
        let shared = work
            .app
            .call(Method::POST, &path, &work.owner, Some(body))
            .await;
        assert_eq!(shared.status, 201, "{}", shared.text);
    };
    let path = format!("{ANALYSES}/{id}");
    share(first).await;
    let one = work.app.call(Method::GET, &path, &grace, None).await;
    assert_eq!(one.status, 404, "{}", one.text);
    share(second).await;
    let both = work.app.call(Method::GET, &path, &grace, None).await;
    assert_eq!(both.status, 200, "{}", both.text);
    let admin = work.app.call(Method::GET, &path, &work.admin, None).await;
    assert_eq!(admin.status, 200, "{}", admin.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_compared_run_takes_its_comparison_and_leaves_the_other_run() {
    let ready = crate::attribution_follow::settled_ready().await;
    let (id, first, second) = compared(&ready).await;
    let work = &ready.work;
    let path = format!("/api/v1/runs/{first}");
    let deleted = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let path = format!("/api/v1/analyses/{id}");
    let gone = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(gone.status, 404, "{}", gone.text);
    let path = format!("/api/v1/runs/{second}");
    let kept = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(kept.status, 200, "{}", kept.text);
    ready.work.app.stop().await;
}
