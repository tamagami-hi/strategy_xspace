use crate::limits::support::{Ready, ready};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward::finished;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::analysis::seed;
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";

async fn swept(ready: &Ready) -> Uuid {
    let work = &ready.work;
    let body = grid_body(work.strategy);
    let reply = work
        .app
        .call(Method::POST, SWEEPS, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(ready, id).await;
    id
}

async fn automatic_of(ready: &Ready, sweep: Uuid) -> Uuid {
    sqlx::query_scalar("select id from analyses where $1 = any(subject_ids) and automatic")
        .bind(sweep)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

async fn ended(ready: &Ready, analysis: Uuid) {
    sqlx::query("update analyses set status = 'done', results_bytes = 9 where id = $1")
        .bind(analysis)
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
}

async fn analysed(ready: &Ready) -> (Uuid, Uuid) {
    let sweep = swept(ready).await;
    let automatic = automatic_of(ready, sweep).await;
    ended(ready, automatic).await;
    (sweep, automatic)
}

fn asked(sweep: Uuid) -> Value {
    json!({"subject_kind": "sweep", "subject_ids": [sweep], "kind": "full"})
}

async fn ask(ready: &Ready, body: Value) -> crate::app::Reply {
    let work = &ready.work;
    work.app
        .call(Method::POST, ANALYSES, &work.owner, Some(body))
        .await
}

#[derive(sqlx::FromRow)]
struct Row {
    subject_kind: String,
    kind: String,
    automatic: bool,
    seed: String,
    output_path: String,
}

async fn row_of(ready: &Ready, id: &str) -> Row {
    sqlx::query_as(
        "select subject_kind, kind, automatic, seed::text as seed, output_path from analyses \
         where id = $1::uuid",
    )
    .bind(id)
    .fetch_one(&ready.work.app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_finished_sweep_is_analysed_again_in_its_own_folder_and_its_seed_is_kept() {
    let ready = ready().await;
    let (sweep, automatic) = analysed(&ready).await;
    let mut body = asked(sweep);
    body["seed"] = json!("7");
    body["parameters"] = json!({"sharpe_difference": {"reps": 99}});
    let reply = ask(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["analysis_id"].as_str().unwrap();
    assert!(reply.body["job_id"].is_string(), "{}", reply.text);
    let row = row_of(&ready, id).await;
    assert_eq!(
        (row.subject_kind.as_str(), row.kind.as_str()),
        ("sweep", "full")
    );
    assert!(!row.automatic);
    assert_eq!(row.seed, "7");
    let owner = ready.work.owner_id;
    assert_eq!(
        row.output_path,
        format!("users/{owner}/sweeps/{sweep}/analysis/base")
    );
    let work = &ready.work;
    let path = format!("{SWEEPS}/{sweep}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.body["analysis_id"], json!(id), "{}", read.text);
    let replaced: i64 = sqlx::query_scalar("select results_bytes from analyses where id = $1")
        .bind(automatic)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    assert_eq!(replaced, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_seed_left_out_comes_from_the_sweep_and_the_kind() {
    let ready = ready().await;
    let (sweep, _) = analysed(&ready).await;
    let mut body = asked(sweep);
    body["kind"] = json!("validation");
    let reply = ask(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let row = row_of(&ready, reply.body["analysis_id"].as_str().unwrap()).await;
    assert_eq!(row.seed, seed(sweep, None, "validation").to_string());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_still_being_analysed_or_not_done_is_refused() {
    let ready = ready().await;
    let sweep = swept(&ready).await;
    let waiting = ask(&ready, asked(sweep)).await;
    assert_eq!(waiting.status, 409, "{}", waiting.text);
    ended(&ready, automatic_of(&ready, sweep).await).await;
    sqlx::query("update sweeps set status = 'running' where id = $1")
        .bind(sweep)
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
    let running = ask(&ready, asked(sweep)).await;
    assert_eq!(running.status, 409, "{}", running.text);
    assert_eq!(
        running.body["error"]["code"], "conflict",
        "{}",
        running.text
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_body_that_does_not_fit_a_sweep_is_refused() {
    let ready = ready().await;
    let (sweep, _) = analysed(&ready).await;
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut body = asked(sweep);
        edit(&mut body);
        body
    };
    for (body, status) in [
        (
            with(&|body| body["subject_ids"] = json!([sweep, sweep])),
            400,
        ),
        (with(&|body| body["subject_ids"] = json!([])), 400),
        (
            with(&|body| body["adjustment_id"] = json!(Uuid::now_v7())),
            400,
        ),
        (with(&|body| body["kind"] = json!("regimes")), 400),
        (with(&|body| body["kind"] = json!("monte_carlo")), 400),
        (
            with(&|body| body["subject_ids"] = json!([Uuid::now_v7()])),
            404,
        ),
        (with(&|body| body["subject_kind"] = json!("guess")), 400),
    ] {
        let reply = ask(&ready, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn only_the_owner_asks_and_the_sweep_s_readers_read() {
    let ready = ready().await;
    let (sweep, automatic) = analysed(&ready).await;
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    for caller in [&bob, &work.admin] {
        let reply = work
            .app
            .call(Method::POST, ANALYSES, caller, Some(asked(sweep)))
            .await;
        assert_eq!(reply.status, 404, "{}", reply.text);
    }
    let opened: i64 =
        sqlx::query_scalar("select count(*) from audit_events where action = 'admin_opened'")
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    assert_eq!(opened, 0, "an admin who only asks has opened nothing");
    let path = format!("{ANALYSES}/{automatic}");
    for (caller, status) in [(&work.owner, 200), (&work.admin, 200), (&bob, 404)] {
        let read = work.app.call(Method::GET, &path, caller, None).await;
        assert_eq!(read.status, status, "{}", read.text);
    }
    ready.work.app.stop().await;
}
