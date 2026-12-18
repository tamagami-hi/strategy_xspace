use crate::limits::support::{Ready, ready};
use crate::market_read::job_ended;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::analysis_rows::{self, NewAnalysis};
use ssp_app::jobs::queue::{self, Kind};
use uuid::Uuid;

async fn listed(ready: &Ready) -> Vec<Value> {
    let work = &ready.work;
    let path = "/api/v1/jobs?order=newest&limit=50";
    let reply = work.app.call(Method::GET, path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["items"].as_array().unwrap().clone()
}

async fn listed_by_admin(ready: &Ready) -> Vec<Value> {
    let work = &ready.work;
    let path = format!("/api/v1/admin/jobs?owner_id={}&limit=100", work.owner_id);
    let reply = work.app.call(Method::GET, &path, &work.admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["items"].as_array().unwrap().clone()
}

async fn run_name(ready: &Ready) -> String {
    sqlx::query_scalar("select name from runs where id = $1")
        .bind(ready.run)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

async fn named(ready: &Ready) -> Value {
    let name = run_name(ready).await;
    json!({"subject_kind": "run", "subjects": [{"id": ready.run, "name": name}]})
}

fn subject_of(item: &Value) -> Value {
    let analysis = &item["analysis"];
    match analysis.is_null() {
        true => Value::Null,
        false => json!({
            "subject_kind": analysis["subject_kind"],
            "subjects": analysis["subjects"],
        }),
    }
}

async fn margin_read_of(ready: &Ready, owner: Uuid) -> String {
    let app = &ready.work.app;
    let now = app.clock.now();
    let id = Uuid::now_v7();
    let output = format!("users/{owner}/runs/{}/analysis/base-margin", ready.run);
    let margin = NewAnalysis {
        id,
        owner,
        subject_kind: "run",
        subject_ids: &[ready.run],
        adjustment: None,
        kind: "margin",
        parameters: &json!({}),
        seed: "1",
        output_path: &output,
    };
    let mut connection = app.pool.acquire().await.unwrap();
    analysis_rows::insert(&mut connection, &margin, now)
        .await
        .unwrap();
    let target = json!({ "analysis_id": id });
    let mine = Some(ready.work.owner_id);
    let job = queue::enqueue(&mut connection, mine, Kind::MarketRead, &target, now)
        .await
        .unwrap();
    job.id.to_string()
}

async fn charts_after(ready: &Ready, read: &str) {
    let app = &ready.work.app;
    let target: sqlx::types::Json<Value> =
        sqlx::query_scalar("select target from jobs where id = $1::uuid")
            .bind(read)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let mine = Some(ready.work.owner_id);
    let now = app.clock.now();
    queue::enqueue(&mut connection, mine, Kind::Analysis, &target.0, now)
        .await
        .unwrap();
}

async fn attribution_read_ended(ready: &Ready) {
    let pool = &ready.work.app.pool;
    let read: Uuid =
        sqlx::query_scalar("select id from jobs where kind = 'market_read' and owner_id = $1")
            .bind(ready.work.owner_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(job_ended(pool, read).await.0, "done");
}

fn job_in(items: &[Value], id: &str) -> Value {
    let found = items.iter().find(|item| item["job_id"] == id);
    found.unwrap_or_else(|| panic!("no job {id}")).clone()
}

fn sorted(mut found: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    found.sort();
    found
}

fn titles(items: &[Value]) -> Vec<(String, Option<String>)> {
    let read =
        |item: &Value, at: &str| item.pointer(at).and_then(Value::as_str).map(str::to_string);
    let pairs = items.iter().map(|item| {
        let kind = read(item, "/kind").unwrap_or_default();
        (kind, read(item, "/analysis/title"))
    });
    sorted(pairs.collect())
}

fn admin_names(items: &[Value]) -> Vec<(String, Option<String>)> {
    let pairs = items.iter().map(|item| {
        let kind = item["kind"].as_str().unwrap_or_default().to_string();
        (kind, item["name"].as_str().map(str::to_string))
    });
    sorted(pairs.collect())
}

fn owned(wanted: &[(&str, Option<String>)]) -> Vec<(String, Option<String>)> {
    let pairs = wanted
        .iter()
        .map(|(kind, name)| (kind.to_string(), name.clone()));
    sorted(pairs.collect())
}

#[tokio::test]
async fn a_listed_analysis_job_names_what_it_analyses_and_another_job_names_nothing() {
    let ready = ready().await;
    let items = listed(&ready).await;
    let of_kind = |kind: &str| {
        let found = items.iter().find(|item| item["kind"] == kind);
        found.unwrap_or_else(|| panic!("no {kind} job")).clone()
    };
    assert_eq!(subject_of(&of_kind("analysis")), named(&ready).await);
    assert_eq!(of_kind("builder_run")["analysis"], Value::Null);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_market_read_job_names_the_run_its_analysis_reads() {
    let ready = ready().await;
    let job = margin_read_of(&ready, ready.work.owner_id).await;
    let items = listed(&ready).await;
    assert_eq!(subject_of(&job_in(&items, &job)), named(&ready).await);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_job_whose_analysis_is_another_user_s_names_nothing() {
    let ready = ready().await;
    let work = &ready.work;
    work.app.user(&work.admin, "ben").await;
    let ben: Uuid = sqlx::query_scalar("select id from users where username = 'ben'")
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let job = margin_read_of(&ready, ben).await;
    let items = listed(&ready).await;
    assert_eq!(job_in(&items, &job)["analysis"], Value::Null);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn each_follow_up_job_of_a_finished_run_says_what_it_does_on_both_lists() {
    let ready = ready().await;
    attribution_read_ended(&ready).await;
    let margin = margin_read_of(&ready, ready.work.owner_id).await;
    charts_after(&ready, &margin).await;
    let said = |text: &str| Some(text.to_string());
    let wanted = [
        ("builder_run", None),
        ("analysis", said("Full analysis")),
        ("market_read", said("Greek attribution")),
        ("analysis", said("Charts of the Greek attribution")),
        ("market_read", said("Margin")),
        ("analysis", said("Charts of the margin")),
    ];
    assert_eq!(titles(&listed(&ready).await), owned(&wanted));
    let run = run_name(&ready).await;
    let named: Vec<(&str, Option<String>)> = wanted
        .iter()
        .map(|(kind, title)| {
            let name = title
                .as_ref()
                .map_or(run.clone(), |title| format!("{title} of {run}"));
            (*kind, Some(name))
        })
        .collect();
    assert_eq!(admin_names(&listed_by_admin(&ready).await), owned(&named));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_job_of_no_analysis_keeps_its_name_on_both_lists() {
    let ready = ready().await;
    let app = &ready.work.app;
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    let mine = Some(ready.work.owner_id);
    queue::enqueue(&mut connection, mine, Kind::MarketScan, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    let items = listed(&ready).await;
    let run_job = items.iter().find(|item| item["kind"] == "builder_run");
    let scan_job = items.iter().find(|item| item["kind"] == "market_scan");
    assert_eq!(run_job.unwrap()["analysis"], Value::Null);
    assert_eq!(scan_job.unwrap()["analysis"], Value::Null);
    let by_admin = listed_by_admin(&ready).await;
    let name_of = |kind: &str| {
        let found = by_admin.iter().find(|item| item["kind"] == kind);
        found.unwrap_or_else(|| panic!("no {kind} job"))["name"].clone()
    };
    assert_eq!(name_of("builder_run"), json!(run_name(&ready).await));
    assert_eq!(name_of("market_scan"), Value::Null);
    ready.work.app.stop().await;
}
