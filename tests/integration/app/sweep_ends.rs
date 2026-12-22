use crate::app::START;
use crate::limits::support::ready;
use crate::market_read::{ask_for, asked, job};
use crate::run_delete::analysis;
use crate::sweep_job::{spills_under, status_of, swept};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::json;
use ssp_app::jobs::builder::run_folder;
use std::time::Duration as Wait;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

const IN_SESSION: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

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
    assert_eq!(
        spills_under(work.app.data_path()),
        Vec::<std::path::PathBuf>::new()
    );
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

async fn set_job(work: &crate::limits::support::Work, job: Uuid, status: &str, by: Option<&str>) {
    sqlx::query("update jobs set status = $2, claimed_by = $3 where id = $1")
        .bind(job)
        .bind(status)
        .bind(by)
        .execute(&work.app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn with_the_hold_on_a_trial_s_market_read_holds_the_delete_and_a_queued_one_goes_with_the_sweep()
 {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let trial: Uuid = sqlx::query_scalar("select id from runs where sweep_id = $1 limit 1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    crate::hold::switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (_, read) = asked(&ask_for(work, trial, "attribution").await);
    let path = format!("{SWEEPS}/{id}");
    set_job(work, read, "running", Some("a runner")).await;
    let held = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(held.status, 409, "{}", held.text);
    set_job(work, read, "queued", None).await;
    let deleted = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(job(&work.app.pool, read).await.1, "cancelled");
    ready.work.app.stop().await;
}
