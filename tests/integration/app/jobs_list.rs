use crate::app::{Auth, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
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
    ben: Auth,
    oldest_first: Vec<(String, &'static str)>,
}

async fn user_id(pool: &PgPool, username: &str) -> Uuid {
    sqlx::query_scalar("select id from users where username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn job_of(app: &TestApp, owner: Uuid, status: &str) -> String {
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
    app.clock.advance(Duration::seconds(1));
    job.id.to_string()
}

async fn made() -> Made {
    let app = TestApp::start_held(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let ben = app.user(&admin, "ben").await;
    let (owner, other) = (
        user_id(&app.pool, "ann").await,
        user_id(&app.pool, "ben").await,
    );
    let mut oldest_first = Vec::new();
    for status in STATUSES.iter().cycle().take(MADE) {
        oldest_first.push((job_of(&app, owner, status).await, *status));
        job_of(&app, other, status).await;
    }
    Made {
        app,
        ann,
        ben,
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

fn finished_ids(made: &Made) -> Vec<String> {
    let finished = made.oldest_first.iter();
    let finished = finished.filter(|(_, status)| !ACTIVE.contains(status));
    finished.map(|(id, _)| id.clone()).collect()
}

async fn refused(made: &Made, path: &str) -> Value {
    let reply = made.app.call(Method::GET, path, &made.ann, None).await;
    assert_eq!(reply.status, 400, "{path}: {}", reply.text);
    reply.body
}

#[tokio::test]
async fn another_user_s_jobs_are_never_listed_in_any_order() {
    let made = made().await;
    for order in ["oldest", "newest", "finished"] {
        let path = format!(
            "/api/v1/jobs?status=queued,done,running,failed,claimed,cancelled&order={order}&limit=50"
        );
        let mine = read(&made, &path).await;
        let theirs = made.app.call(Method::GET, &path, &made.ben, None).await;
        let shared: Vec<String> = ids(&mine)
            .into_iter()
            .filter(|id| ids(&theirs.body).contains(id))
            .collect();
        assert_eq!(shared, Vec::<String>::new(), "{order}");
        assert!(
            ids(&mine)
                .iter()
                .all(|id| made.oldest_first.iter().any(|(own, _)| own == id))
        );
    }
    made.app.stop().await;
}

#[tokio::test]
async fn an_unknown_status_answers_an_empty_page_as_before() {
    let made = made().await;
    let none = read(&made, "/api/v1/jobs?status=bogus").await;
    assert_eq!(
        (none["items"].clone(), none["total"].clone()),
        (json!([]), json!(0))
    );
    let queued = read(&made, "/api/v1/jobs?status=queued,bogus").await;
    assert_eq!(queued["total"], 2);
    made.app.stop().await;
}

#[tokio::test]
async fn the_finished_order_reads_the_job_that_finished_last_first_whenever_it_was_made() {
    let made = made().await;
    let finished = finished_ids(&made);
    for (at, id) in finished.iter().enumerate() {
        let minutes = 60 - at as i32;
        sqlx::query(
            "update jobs set finished_at = created_at + make_interval(mins => $2) \
             where id = $1::uuid",
        )
        .bind(id)
        .bind(minutes)
        .execute(&made.app.pool)
        .await
        .unwrap();
    }
    let path = "/api/v1/jobs?status=done,failed,cancelled&order=finished&limit=4";
    let pages = walked(&made, path).await;
    assert_eq!(pages.concat(), finished);
    assert_eq!(pages.len(), 2);
    let any_status = read(&made, "/api/v1/jobs?order=finished&limit=50").await;
    assert_eq!(ids(&any_status), finished);
    assert_eq!(any_status["total"], 6);
    made.app.stop().await;
}

#[tokio::test]
async fn a_cursor_is_refused_by_an_order_that_did_not_give_it() {
    let made = made().await;
    let all: Vec<String> = made.oldest_first.iter().map(|(id, _)| id.clone()).collect();
    let oldest = read(&made, "/api/v1/jobs?limit=2").await;
    let oldest = oldest["next_cursor"].as_str().unwrap().to_string();
    let newest = read(&made, "/api/v1/jobs?order=newest&limit=2").await;
    let newest = newest["next_cursor"].as_str().unwrap().to_string();
    for path in [
        format!("/api/v1/jobs?order=newest&limit=2&cursor={oldest}"),
        format!("/api/v1/jobs?order=finished&limit=2&cursor={oldest}"),
        format!("/api/v1/jobs?limit=2&cursor={newest}"),
        format!("/api/v1/jobs?order=finished&limit=2&cursor={newest}"),
    ] {
        let body = refused(&made, &path).await;
        assert_eq!(body["error"]["code"], "validation_failed", "{path}");
    }
    let untagged = read(&made, &format!("/api/v1/jobs?limit=2&cursor={oldest}")).await;
    assert_eq!(ids(&untagged), all[2..4]);
    made.app.stop().await;
}
