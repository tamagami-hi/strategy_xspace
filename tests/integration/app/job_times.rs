use crate::limits::support::{queued, ready};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use uuid::Uuid;

fn ts(job: &Value, key: &str) -> i64 {
    job[key].as_i64().unwrap_or_else(|| panic!("{key}: {job}"))
}

#[tokio::test]
async fn a_finished_job_says_when_it_was_made_started_and_ended() {
    let ready = ready().await;
    let work = &ready.work;
    let path = "/api/v1/jobs?status=done";
    let listed = work.app.call(Method::GET, path, &work.owner, None).await;
    let items = listed.body["items"].as_array().unwrap();
    let job = items
        .iter()
        .find(|job| job["kind"] == "builder_run")
        .unwrap_or_else(|| panic!("{}", listed.text));
    let (made, started) = (ts(job, "created_ts"), ts(job, "started_ts"));
    let ended = ts(job, "finished_ts");
    assert!(made <= started && started <= ended, "{job}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_job_still_waiting_has_no_start_or_end_yet() {
    let work = queued().await;
    let mut connection = work.app.pool.acquire().await.unwrap();
    let target = json!({"run_id": Uuid::now_v7()});
    let now = work.app.clock.now();
    let owner = Some(work.owner_id);
    queue::enqueue(&mut connection, owner, Kind::BuilderRun, &target, now)
        .await
        .unwrap();
    drop(connection);
    let listed = work
        .app
        .call(Method::GET, "/api/v1/jobs", &work.owner, None)
        .await;
    let job = &listed.body["items"][0];
    assert!(job["created_ts"].is_i64(), "{job}");
    assert!(job["started_ts"].is_null(), "{job}");
    assert!(job["finished_ts"].is_null(), "{job}");
    work.app.stop().await;
}
