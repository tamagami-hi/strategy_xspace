use crate::limits::support::ready;
use crate::market_read::{analysis, ask_for, asked, job, job_ended, rate, run_files};
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use ssp_core::smile::Row;
use ssp_core::smile::part::{RECORD_FILE, SmileRecord};
use ssp_core::smile::table::SMILE_FILE;
use std::collections::BTreeMap;
use std::path::PathBuf;

const SMILE: &str = "smile";
const FOLDER: &str = "analysis/base-smile";

fn without_smile(mut files: BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, Vec<u8>> {
    files.retain(|path, _| !path.starts_with(FOLDER));
    files
}

#[tokio::test]
async fn a_smile_reads_the_admin_s_rate_at_job_time_and_hands_the_worker_its_rows() {
    let ready = ready().await;
    let work = &ready.work;
    let row = rate(&work.app, "2026-01-01").await;
    let before = without_smile(run_files(&ready));
    let (id, read) = asked(&ask_for(work, ready.run, SMILE).await);
    assert_eq!(job(&work.app.pool, read).await.0, "market_read");
    assert_eq!(
        job_ended(&work.app.pool, read).await,
        ("done".to_string(), None)
    );
    let (status, output, _) = analysis(&work.app.pool, id).await;
    assert_eq!(status, "queued");
    assert!(output.ends_with(FOLDER), "{output}");
    let follow: Vec<String> = sqlx::query_scalar(
        "select status from jobs where kind = 'analysis' and target->>'analysis_id' = $1",
    )
    .bind(id.to_string())
    .fetch_all(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(follow, ["queued"]);
    let view = work.app.data_path().join(&output).join("view");
    let rows: Vec<Row> = read_table(&view.join(SMILE_FILE)).unwrap();
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .any(|found| found.risk_free_rate_id == Some(row)),
        "{rows:?}"
    );
    let record: SmileRecord = read_json(&view.join(RECORD_FILE)).unwrap();
    assert!(record.has_chain);
    assert_eq!(record.risk_free_rates[0].id, row);
    for name in ["view.json", "daily.parquet", "trades.parquet"] {
        assert!(view.join(name).is_file(), "{name}");
    }
    assert_eq!(without_smile(run_files(&ready)), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_no_rate_in_the_table_every_row_says_so_and_the_job_still_ends() {
    let ready = ready().await;
    let work = &ready.work;
    let (id, read) = asked(&ask_for(work, ready.run, SMILE).await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    let (_, output, _) = analysis(&work.app.pool, id).await;
    let view = work.app.data_path().join(&output).join("view");
    let rows: Vec<Row> = read_table(&view.join(SMILE_FILE)).unwrap();
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .all(|row| row.unknown.map(|reason| reason.name()) == Some("no_rate")),
        "{rows:?}"
    );
    ready.work.app.stop().await;
}
