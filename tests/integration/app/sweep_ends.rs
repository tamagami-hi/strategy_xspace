use crate::limits::support::ready;
use crate::run_delete::analysis;
use crate::sweep_job::{status_of, swept};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::json;
use ssp_app::jobs::builder::run_folder;
use std::time::Duration as Wait;
use uuid::Uuid;

#[tokio::test]
async fn a_listed_sweep_names_the_same_best_trial_as_its_read() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    let listed = work.app.call(Method::GET, SWEEPS, &work.owner, None).await;
    assert_eq!(
        listed.body["items"][0]["best_trial"],
        read.body["best_trial"]
    );
    assert!(read.body["best_trial"].is_object(), "{}", read.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_cancelled_sweep_leaves_no_folder_its_rows_do_not_count() {
    let ready = ready().await;
    let work = &ready.work;
    let reply = post(&work.app, &work.owner, grid_body(work.strategy)).await;
    let id: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    let cancel = format!("{SWEEPS}/{id}/cancel");
    let asked = work
        .app
        .call(Method::POST, &cancel, &work.owner, Some(json!({})))
        .await;
    assert!([202, 409].contains(&asked.status), "{}", asked.text);
    tokio::time::timeout(Wait::from_secs(30), async {
        while !["done", "cancelled"].contains(&status_of(&ready, id).await.as_str()) {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(Wait::from_millis(300)).await;
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("select id, status from runs where sweep_id = $1")
            .bind(id)
            .fetch_all(&work.app.pool)
            .await
            .unwrap();
    for (trial, status) in rows {
        let folder = run_folder(work.app.data_path(), work.owner_id, trial);
        assert_eq!(folder.exists(), status == "done", "{trial} {status}");
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_deleted_sweep_takes_the_folder_of_a_comparison_of_its_trial() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let trial: Uuid = sqlx::query_scalar("select id from runs where sweep_id = $1 limit 1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let compared = analysis(work, work.owner_id, "compare", trial).await;
    let path = format!("{SWEEPS}/{id}");
    let deleted = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert!(!compared.exists());
    ready.work.app.stop().await;
}
