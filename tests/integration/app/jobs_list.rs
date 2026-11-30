use crate::app::{Auth, TestApp};
use crate::limits::support::ready;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);
const STATUSES: [&str; 6] = [
    "queued",
    "done",
    "running",
    "failed",
    "claimed",
    "cancelled",
];
const ACTIVE: [&str; 3] = ["queued", "claimed", "running"];
const MADE: usize = 12;

struct Made {
    app: TestApp,
    ann: Auth,
    oldest_first: Vec<(String, &'static str)>,
}

async fn made() -> Made {
    let app = TestApp::start_held(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner: Uuid = sqlx::query_scalar("select id from users where username = 'ann'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let mut oldest_first = Vec::new();
    for status in STATUSES.iter().cycle().take(MADE) {
        let mut connection = app.pool.acquire().await.unwrap();
        let target = json!({"run_id": Uuid::now_v7()});
        let now = app.clock.now();
        let job = queue::enqueue(&mut connection, Some(owner), Kind::BuilderRun, &target, now)
            .await
            .unwrap();
        sqlx::query("update jobs set status = $2 where id = $1")
            .bind(job.id)
            .bind(status)
            .execute(&mut *connection)
            .await
            .unwrap();
        oldest_first.push((job.id.to_string(), *status));
        app.clock.advance(Duration::seconds(1));
    }
    Made {
        app,
        ann,
        oldest_first,
    }
}

fn ids(page: &Value) -> Vec<String> {
    let items = page["items"].as_array().unwrap_or_else(|| panic!("{page}"));
    items
        .iter()
        .map(|item| item["job_id"].as_str().unwrap().to_string())
        .collect()
}

async fn read(made: &Made, path: &str) -> Value {
    let reply = made.app.call(Method::GET, path, &made.ann, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

async fn walked(made: &Made, path: &str) -> Vec<Vec<String>> {
    let mut pages = vec![read(made, path).await];
    while let Some(cursor) = pages.last().unwrap()["next_cursor"].as_str() {
        let next = read(made, &format!("{path}&cursor={cursor}")).await;
        pages.push(next);
    }
    pages.iter().map(ids).collect()
}

#[tokio::test]
async fn several_statuses_answer_newest_first_and_the_cursor_keeps_that_order() {
    let made = made().await;
    let active: Vec<String> = made
        .oldest_first
        .iter()
        .rev()
        .filter(|(_, status)| ACTIVE.contains(status))
        .map(|(id, _)| id.clone())
        .collect();
    let path = "/api/v1/jobs?status=queued,claimed,running&order=newest&limit=4";
    let first = read(&made, path).await;
    assert_eq!(first["total"], 6);
    let pages = walked(&made, path).await;
    assert_eq!(pages, [active[..4].to_vec(), active[4..].to_vec()]);
    let finished = read(
        &made,
        "/api/v1/jobs?status=done,failed,cancelled&order=newest&limit=1",
    )
    .await;
    let newest_finished = made
        .oldest_first
        .iter()
        .rev()
        .find(|(_, status)| !ACTIVE.contains(status));
    assert_eq!(ids(&finished), [newest_finished.unwrap().0.clone()]);
    assert_eq!(finished["total"], 6);
    made.app.stop().await;
}

#[tokio::test]
async fn without_an_order_the_route_answers_oldest_first_as_the_previous_release_reads_it() {
    let made = made().await;
    let all: Vec<String> = made.oldest_first.iter().map(|(id, _)| id.clone()).collect();
    let pages = walked(&made, "/api/v1/jobs?limit=5").await;
    assert_eq!(pages.concat(), all);
    assert_eq!(pages.len(), 3);
    let oldest = walked(&made, "/api/v1/jobs?order=oldest&limit=5").await;
    assert_eq!(oldest, pages);
    let done: Vec<String> = made
        .oldest_first
        .iter()
        .filter(|(_, status)| *status == "done")
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(ids(&read(&made, "/api/v1/jobs?status=done").await), done);
    made.app.stop().await;
}

#[tokio::test]
async fn an_order_the_route_does_not_know_is_refused() {
    let made = made().await;
    let path = "/api/v1/jobs?order=sideways";
    let refused = made.app.call(Method::GET, path, &made.ann, None).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "bad_request");
    made.app.stop().await;
}

#[tokio::test]
async fn a_listed_analysis_job_names_what_it_analyses_and_another_job_names_nothing() {
    let ready = ready().await;
    let work = &ready.work;
    let name: String = sqlx::query_scalar("select name from runs where id = $1")
        .bind(ready.run)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let path = "/api/v1/jobs?order=newest&limit=50";
    let listed = work.app.call(Method::GET, path, &work.owner, None).await;
    let items = listed.body["items"].as_array().unwrap();
    let of_kind = |kind: &str| {
        items
            .iter()
            .find(|item| item["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} job: {}", listed.text))
    };
    let subjects = json!([{"id": ready.run, "name": name}]);
    let named = json!({"subject_kind": "run", "subjects": subjects});
    assert_eq!(of_kind("analysis")["analysis"], named);
    assert_eq!(of_kind("builder_run")["analysis"], Value::Null);
    ready.work.app.stop().await;
}
