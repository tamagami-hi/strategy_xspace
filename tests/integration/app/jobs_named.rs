use crate::limits::support::{Ready, ready};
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

async fn named(ready: &Ready) -> Value {
    let name: String = sqlx::query_scalar("select name from runs where id = $1")
        .bind(ready.run)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    json!({"subject_kind": "run", "subjects": [{"id": ready.run, "name": name}]})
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

fn job_in(items: &[Value], id: &str) -> Value {
    let found = items.iter().find(|item| item["job_id"] == id);
    found.unwrap_or_else(|| panic!("no job {id}")).clone()
}

#[tokio::test]
async fn a_listed_analysis_job_names_what_it_analyses_and_another_job_names_nothing() {
    let ready = ready().await;
    let items = listed(&ready).await;
    let of_kind = |kind: &str| {
        let found = items.iter().find(|item| item["kind"] == kind);
        found.unwrap_or_else(|| panic!("no {kind} job")).clone()
    };
    assert_eq!(of_kind("analysis")["analysis"], named(&ready).await);
    assert_eq!(of_kind("builder_run")["analysis"], Value::Null);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_market_read_job_names_the_run_its_analysis_reads() {
    let ready = ready().await;
    let job = margin_read_of(&ready, ready.work.owner_id).await;
    let items = listed(&ready).await;
    assert_eq!(job_in(&items, &job)["analysis"], named(&ready).await);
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
