use super::*;
use aws_lc_rs::digest::{SHA256, digest};
use reqwest::Method;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut kept = BTreeMap::new();
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            kept.extend(files(&path));
        } else {
            let bytes = std::fs::read(&path).unwrap();
            kept.insert(path, digest(&SHA256, &bytes).as_ref().to_vec());
        }
    }
    kept
}

fn finished(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let attribution = root.join("analysis").join("base-attribution");
    files(root)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(&attribution))
        .collect()
}

async fn result(pool: &PgPool, run: Uuid) -> (String, Option<Value>, Option<i64>, Option<Value>) {
    sqlx::query_as(
        "select r.status, r.metrics, r.results_bytes, j.progress from runs r join jobs j \
         on j.kind = 'builder_run' and j.target->>'run_id' = r.id::text where r.id = $1",
    )
    .bind(run)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_rate_deferred_py2_followup_keeps_finished_output_progress_and_its_single_trial() {
    let archive = crate::builder::examples();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let owner = app.user(&admin, "ann").await;
    let owner_id = crate::isolation::caller_of(&app, "ann").await.id;
    let strategy = crate::runs::strategy_of(&app, &owner, "retained straddle", "NIFTY").await;
    let work = Work {
        app,
        admin,
        owner,
        owner_id,
        strategy,
    };
    seed_jobs(&work, owner_id, 29, "done").await;
    let response = crate::runs::post_run(
        &work.app,
        &work.owner,
        crate::runs::run_body(strategy, "2026-10-26", "2026-10-28"),
    )
    .await;
    assert_eq!(response.status, 202, "{}", response.text);
    let run = response.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        crate::builder::ended(&work.app, run).await,
        ("done".into(), None)
    );
    let before = result(&work.app.pool, run).await;
    assert!(before.2.is_some_and(|bytes| bytes > 0));
    assert!(before.3.as_ref().unwrap()["folder"].is_string());
    let folder = ssp_app::jobs::builder::run_folder(work.app.data_path(), owner_id, run);
    let output = finished(&folder);
    assert!(!output.is_empty());
    assert!(jobs(&work.app.pool, run).await.is_empty());
    assert_eq!(recent(&work).await, 30);
    let intent = intents(&work.app.pool, run).await;
    assert_eq!(intent.len(), 1);
    work.app.clock.advance(Duration::minutes(1));
    let admitted = wait_for_job(&work.app.pool, run).await;
    assert_eq!(admitted.0, intent[0].0);
    assert_eq!(
        follow(&work.app.pool, run, work.app.clock.now()).await,
        Some(admitted)
    );
    assert_eq!(result(&work.app.pool, run).await, before);
    assert_eq!(finished(&folder), output);
    let trials: i64 = sqlx::query_scalar("select count(*) from trial_ledger where run_id = $1")
        .bind(run)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    assert_eq!(trials, 1);
    let cancelled = work
        .app
        .call(
            Method::POST,
            &format!("/api/v1/runs/{run}/cancel"),
            &work.owner,
            Some(json!({})),
        )
        .await;
    error(&cancelled, 409, "conflict");
    assert_eq!(jobs(&work.app.pool, run).await, vec![admitted]);
    work.app.stop().await;
}

#[tokio::test]
async fn an_over_quota_automatic_followup_retains_its_result_until_the_configured_quota_allows_it()
{
    let work = queued().await;
    let run = stored(&work.app.pool, work.owner_id, work.strategy).await;
    quota(&work, Some(0)).await;
    assert!(
        follow(&work.app.pool, run, work.app.clock.now())
            .await
            .is_none()
    );
    let intent = intents(&work.app.pool, run).await;
    assert_eq!(intent.len(), 1);
    quota(&work, Some(7)).await;
    let admitted = wait_for_job(&work.app.pool, run).await;
    assert_eq!(admitted.0, intent[0].0);
    let stored: (String, i64) =
        sqlx::query_as("select status, results_bytes from runs where id = $1")
            .bind(run)
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    assert_eq!(stored, ("done".into(), 7));
    work.app.stop().await;
}
