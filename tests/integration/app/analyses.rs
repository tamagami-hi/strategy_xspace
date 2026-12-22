use crate::limits::support::{Ready, Work, ready};
use arrow::ipc::reader::StreamReader;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::http::arrow::ARROW_TYPE;
use ssp_app::jobs::analysis::seed;
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::SSP_SCHEMA;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";

pub(crate) async fn base_of(work: &Work, run: Uuid) -> Uuid {
    sqlx::query_scalar("select id from analyses where $1 = any(subject_ids) and automatic")
        .bind(run)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

pub(crate) fn base_folder(ready: &Ready) -> PathBuf {
    let work = &ready.work;
    run_folder(work.app.data_path(), work.owner_id, ready.run).join("analysis/base")
}

pub(crate) async fn ended(ready: &Ready, id: Uuid) {
    let pool = &ready.work.app.pool;
    sqlx::query("update analyses set status = 'done', results_bytes = 9 where id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}

pub(crate) fn finished(ready: &Ready, id: Uuid) {
    let folder = base_folder(ready);
    fs::create_dir_all(folder.join("figures")).unwrap();
    fs::create_dir_all(folder.join("tables")).unwrap();
    let report = json!({
        "status": "complete", "items": {"permutation.p_value": {"value": 0.5, "n": 3}},
        "failed": [], "figures": ["permutation"], "tables": ["days"], "missing": {},
        "ssp_schema": SSP_SCHEMA,
    });
    fs::write(folder.join("report.json"), report.to_string()).unwrap();
    let manifest = json!({"analysis_id": id, "ssp_schema": SSP_SCHEMA});
    fs::write(folder.join("manifest.json"), manifest.to_string()).unwrap();
    let figure = json!({"data": [], "ssp_schema": SSP_SCHEMA});
    fs::write(folder.join("figures/permutation.json"), figure.to_string()).unwrap();
    fs::copy(
        folder.join("view/daily.parquet"),
        folder.join("tables/days.parquet"),
    )
    .unwrap();
}

pub(crate) async fn get(ready: &Ready, path: &str) -> crate::app::Reply {
    let work = &ready.work;
    work.app.call(Method::GET, path, &work.owner, None).await
}

pub(crate) async fn ask(ready: &Ready, body: Value) -> crate::app::Reply {
    let work = &ready.work;
    work.app
        .call(Method::POST, ANALYSES, &work.owner, Some(body))
        .await
}

#[tokio::test]
async fn an_automatic_analysis_reads_its_status_then_its_outputs() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    let path = format!("{ANALYSES}/{id}");
    let waiting = get(&ready, &path).await;
    assert_eq!(waiting.status, 200, "{}", waiting.text);
    assert_eq!(waiting.body["status"], "queued");
    assert_eq!(waiting.body["figures"], json!([]));
    let early = get(&ready, &format!("{path}/report")).await;
    assert_eq!(early.status, 409, "{}", early.text);
    finished(&ready, id);
    let done = get(&ready, &path).await;
    assert_eq!(done.body["figures"], json!(["permutation"]));
    assert_eq!(done.body["tables"], json!(["days"]));
    let report = get(&ready, &format!("{path}/report")).await;
    assert_eq!(report.body["items"]["permutation.p_value"]["value"], 0.5);
    let figure = get(&ready, &format!("{path}/figures/permutation")).await;
    assert_eq!(figure.body, json!({"data": []}));
    let table = get(&ready, &format!("{path}/tables/days")).await;
    assert_eq!(table.status, 200, "{}", table.text);
    let rows = table.body["rows"].as_array().unwrap();
    assert!(
        !rows.is_empty() && rows[0]["date"].is_string(),
        "{}",
        table.text
    );
    let refused = get(&ready, &format!("{path}/tables/days?format=parquet")).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let streamed = format!("{path}/tables/days?format=arrow");
    let (status, headers, bytes) = ready.work.app.bytes(&streamed, &ready.work.owner).await;
    assert_eq!(status, 200);
    assert_eq!(headers["content-type"], ARROW_TYPE);
    let reader = StreamReader::try_new(Cursor::new(bytes), None).unwrap();
    assert!(reader.schema().field_with_name("date").is_ok());
    let total: usize = reader.map(|batch| batch.unwrap().num_rows()).sum();
    assert_eq!(total, rows.len());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_name_the_report_does_not_list_is_not_found() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    finished(&ready, id);
    for name in ["other", "..%2F..%2Freport"] {
        let figure = get(&ready, &format!("{ANALYSES}/{id}/figures/{name}")).await;
        assert_eq!(figure.status, 404, "{name}: {}", figure.text);
        let table = get(&ready, &format!("{ANALYSES}/{id}/tables/{name}")).await;
        assert_eq!(table.status, 404, "{name}: {}", table.text);
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_is_read_by_its_owner_a_grantee_and_the_admin_alone() {
    let ready = ready().await;
    let work = &ready.work;
    let id = base_of(work, ready.run).await;
    let path = format!("{ANALYSES}/{id}");
    let grace = work.app.user(&work.admin, "grace").await;
    let bob = work.app.user(&work.admin, "bob").await;
    let shares = format!("/api/v1/runs/{}/shares", ready.run);
    let body = json!({"grantee_username": "grace"});
    let shared = work
        .app
        .call(Method::POST, &shares, &work.owner, Some(body))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    assert_eq!(
        work.app.call(Method::GET, &path, &grace, None).await.status,
        200
    );
    assert_eq!(
        work.app
            .call(Method::GET, &path, &work.admin, None)
            .await
            .status,
        200
    );
    assert_eq!(
        work.app.call(Method::GET, &path, &bob, None).await.status,
        404
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_user_asks_for_an_analysis_of_their_run_and_its_seed_is_kept() {
    let ready = ready().await;
    let base = base_of(&ready.work, ready.run).await;
    ended(&ready, base).await;
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "regimes",
                      "parameters": {"states": 2}, "seed": "123"});
    let asked = ask(&ready, body).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let id = asked.body["analysis_id"].as_str().unwrap();
    let read = get(&ready, &format!("{ANALYSES}/{id}")).await;
    assert_eq!(read.body["seed"], "123");
    assert_eq!(read.body["kind"], "regimes");
    assert_eq!(read.body["parameters"], json!({"states": 2}));
    let job = asked.body["job_id"]
        .as_str()
        .unwrap()
        .parse::<Uuid>()
        .unwrap();
    let target: Value = sqlx::query_scalar("select target from jobs where id = $1")
        .bind(job)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    assert_eq!(target["analysis_id"], id);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_seed_left_out_is_derived_and_kept_as_the_worker_reads_it() {
    let ready = ready().await;
    let base = base_of(&ready.work, ready.run).await;
    ended(&ready, base).await;
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "full"});
    let asked = ask(&ready, body).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let id = asked.body["analysis_id"].as_str().unwrap();
    let read = get(&ready, &format!("{ANALYSES}/{id}")).await;
    let expected = seed(ready.run, None, "full").to_string();
    assert_eq!(read.body["seed"], expected);
    assert_eq!(read.body["parameters"], json!({}));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_view_being_analysed_refuses_a_second_analysis_of_its_folder() {
    let ready = ready().await;
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "full"});
    let refused = ask(&ready, body).await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    assert!(refused.text.contains("queued"), "{}", refused.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_new_analysis_replaces_the_old_one_on_disk_in_storage_and_in_its_reads() {
    let ready = ready().await;
    let base = base_of(&ready.work, ready.run).await;
    ended(&ready, base).await;
    finished(&ready, base);
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "regimes"});
    let asked = ask(&ready, body).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let bytes: Option<i64> = sqlx::query_scalar("select results_bytes from analyses where id = $1")
        .bind(base)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    assert_eq!(bytes, Some(0));
    let id = asked.body["analysis_id"].as_str().unwrap();
    let waiting = get(&ready, &format!("{ANALYSES}/{id}")).await;
    assert_eq!(waiting.body["figures"], json!([]), "{}", waiting.text);
    let early = get(&ready, &format!("{ANALYSES}/{id}/report")).await;
    assert_eq!(early.status, 409, "{}", early.text);
    finished(&ready, id.parse().unwrap());
    let replaced = get(&ready, &format!("{ANALYSES}/{base}/report")).await;
    assert_eq!(replaced.status, 404, "{}", replaced.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_bad_kind_seed_or_subject_is_refused_and_a_stranger_cannot_ask() {
    let ready = ready().await;
    let run = ready.run;
    for (body, status) in [
        (
            json!({"subject_kind": "run", "subject_ids": [run], "kind": "guess"}),
            400,
        ),
        (
            json!({"subject_kind": "run", "subject_ids": [run], "kind": "full", "seed": "x"}),
            400,
        ),
        (
            json!({"subject_kind": "run", "subject_ids": [], "kind": "full"}),
            400,
        ),
        (
            json!({"subject_kind": "run", "subject_ids": [run], "kind": "full",
                "parameters": 3}),
            400,
        ),
        (
            json!({"subject_kind": "compare", "subject_ids": [run, run], "kind": "full"}),
            400,
        ),
        (
            json!({"subject_kind": "run", "subject_ids": [Uuid::now_v7()], "kind": "full"}),
            404,
        ),
        (
            json!({"subject_kind": "run", "subject_ids": [run], "kind": "full",
                "adjustment_id": Uuid::now_v7()}),
            404,
        ),
    ] {
        let reply = ask(&ready, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    let body = json!({"subject_kind": "run", "subject_ids": [run], "kind": "full"});
    let refused = work
        .app
        .call(Method::POST, ANALYSES, &bob, Some(body))
        .await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    ready.work.app.stop().await;
}

async fn summed(ready: &Ready, id: Uuid, summary: Value) {
    sqlx::query("update analyses set status = 'done', summary = $2 where id = $1")
        .bind(id)
        .bind(summary)
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_listed_figure_is_served_when_report_json_is_unreadable() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    finished(&ready, id);
    summed(
        &ready,
        id,
        json!({"figures": ["permutation"], "tables": ["days"]}),
    )
    .await;
    fs::write(base_folder(&ready).join("report.json"), "{ torn").unwrap();
    let figure = get(&ready, &format!("{ANALYSES}/{id}/figures/permutation")).await;
    assert_eq!(figure.status, 200, "{}", figure.text);
    assert_eq!(figure.body, json!({"data": []}));
    let table = get(&ready, &format!("{ANALYSES}/{id}/tables/days")).await;
    assert_eq!(table.status, 200, "{}", table.text);
    let read = get(&ready, &format!("{ANALYSES}/{id}")).await;
    assert_eq!(read.body["figures"], json!(["permutation"]));
    assert_eq!(read.body["tables"], json!(["days"]));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_figure_the_summary_does_not_list_is_not_found() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    finished(&ready, id);
    summed(&ready, id, json!({"figures": [], "tables": []})).await;
    let figure = get(&ready, &format!("{ANALYSES}/{id}/figures/permutation")).await;
    assert_eq!(figure.status, 404, "{}", figure.text);
    let table = get(&ready, &format!("{ANALYSES}/{id}/tables/days")).await;
    assert_eq!(table.status, 404, "{}", table.text);
    let read = get(&ready, &format!("{ANALYSES}/{id}")).await;
    assert_eq!(read.body["figures"], json!([]));
    ready.work.app.stop().await;
}
