use crate::adjustments::{Finished, apply, finished};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::results::SSP_SCHEMA;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn kept(done: &Finished, view: &str) -> PathBuf {
    done.folder
        .join("analysis")
        .join(view)
        .join("view")
        .join(METRICS_FILE)
}

async fn analyse(done: &Finished, adjustment: Option<Uuid>) {
    let body = json!({
        "subject_kind": "run", "subject_ids": [done.run], "kind": "full",
        "adjustment_id": adjustment,
    });
    let asked = done
        .app
        .call(Method::POST, ANALYSES, &done.ann, Some(body))
        .await;
    assert_eq!(asked.status, 202, "{}", asked.text);
}

async fn settle(done: &Finished) {
    sqlx::query("update analyses set status = 'done' where status <> 'done'")
        .execute(&done.app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn each_view_s_job_folder_holds_its_metrics_and_an_older_view_has_them_copied_when_analysed()
{
    let done = finished().await;
    let base = kept(&done, "base");
    let run = read(&done.folder.join(METRICS_FILE));
    assert_eq!(read(&base), run);
    let reply = apply(&done, &done.ann, json!({"weekdays": ["wed"]})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let adjustment: Uuid = reply.body["adjustment_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let adjusted = kept(&done, &adjustment.to_string());
    let mut stored = reply.body["metrics"].clone();
    stored["ssp_schema"] = json!(SSP_SCHEMA);
    let written = read(&adjusted);
    assert_eq!(written["net_pnl"], stored["net_pnl"]);
    assert_eq!(written["ssp_schema"], SSP_SCHEMA);
    settle(&done).await;
    fs::remove_file(&base).unwrap();
    fs::remove_file(&adjusted).unwrap();
    analyse(&done, None).await;
    assert_eq!(read(&base), run);
    settle(&done).await;
    analyse(&done, Some(adjustment)).await;
    assert_eq!(read(&adjusted), written);
    done.app.stop().await;
}
