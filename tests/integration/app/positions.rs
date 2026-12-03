use crate::analyses::{ask, base_folder, base_of, ended};
use crate::limits::support::{Ready, ready};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::{Map, Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::metrics::stored::{counted_view, stored_view};
use ssp_core::results::positions::{POSITIONS_FILE, Position};
use ssp_core::results::table::read_table;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use uuid::Uuid;

async fn read(ready: &Ready, path: &str) -> crate::app::Reply {
    let work = &ready.work;
    work.app.call(Method::GET, path, &work.owner, None).await
}

async fn base_trades(ready: &Ready) -> crate::app::Reply {
    let path = format!(
        "/api/v1/runs/{}/trades?adjustment=base&limit=500",
        ready.run
    );
    read(ready, &path).await
}

async fn base_metrics(ready: &Ready) -> Value {
    let path = format!("/api/v1/runs/{}/metrics?adjustment=base", ready.run);
    read(ready, &path).await.body["metrics"].clone()
}

fn metrics_path(ready: &Ready) -> PathBuf {
    let work = &ready.work;
    run_folder(work.app.data_path(), work.owner_id, ready.run).join(METRICS_FILE)
}

#[tokio::test]
async fn a_run_s_trade_list_names_each_leg_s_position_and_its_figures_count_positions() {
    let ready = ready().await;
    let reply = base_trades(&ready).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = reply.body["items"].as_array().unwrap();
    let positions: BTreeSet<u64> = items
        .iter()
        .map(|item| item["position"].as_u64().unwrap())
        .collect();
    assert!(
        positions.len() < items.len(),
        "a straddle's legs share positions"
    );
    let shown = &reply.body["metrics"];
    assert_eq!(shown["trades_counted"], "positions");
    assert_eq!(shown["trades"]["value"], positions.len());
    assert_eq!(shown["legs"], items.len());
    let metrics = base_metrics(&ready).await;
    assert_eq!(metrics["trades_counted"], "positions");
    assert_eq!(metrics["trades"]["value"], positions.len());
    assert_eq!(metrics["legs"]["value"], items.len());
    assert_eq!(metrics["win_rate"], shown["win_rate"]);
    ready.work.app.stop().await;
}

fn kept_before_positions() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples/before-positions")
}

fn files_under(root: &Path, folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(root, &path, found);
        } else {
            found.push(path.strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

fn run_kept_before_positions(ready: &Ready) -> PathBuf {
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, ready.run);
    std::fs::remove_dir_all(&folder).unwrap();
    let source = kept_before_positions();
    let mut names = Vec::new();
    files_under(&source, &source, &mut names);
    for name in names {
        let target = folder.join(&name);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(source.join(&name), target).unwrap();
    }
    folder
}

#[tokio::test]
async fn a_run_the_release_before_positions_kept_is_read_by_position_without_a_rerun() {
    let ready = ready().await;
    let folder = run_kept_before_positions(&ready);
    let view = folder.join("analysis/base/view");
    assert!(!view.join(POSITIONS_FILE).exists());
    let kept: Map<String, Value> =
        serde_json::from_slice(&std::fs::read(metrics_path(&ready)).unwrap()).unwrap();
    assert!(kept.get("trades_counted").is_none());
    let counted = counted_view(&stored_view(&folder, &view).unwrap());
    let wanted = serde_json::to_value(&counted).unwrap();
    let read = base_metrics(&ready).await;
    assert_eq!(read["trades_counted"], "positions");
    assert_eq!(
        (&read["trades"]["value"], &read["legs"]["value"]),
        (&json!(2), &json!(5))
    );
    for key in [
        "win_rate",
        "profit_factor",
        "expectancy_trade",
        "edge_ratio",
        "net_pnl_per_lot",
    ] {
        assert_eq!(read[key], wanted[key], "{key}");
    }
    assert_eq!(read["net_pnl"], kept["net_pnl"]);
    let trades = base_trades(&ready).await;
    let positions: BTreeSet<u64> = trades.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["position"].as_u64().unwrap())
        .collect();
    assert_eq!(positions, BTreeSet::from([1, 2]));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_asked_of_a_view_kept_before_positions_writes_its_positions_first() {
    let ready = ready().await;
    let base = base_of(&ready.work, ready.run).await;
    ended(&ready, base).await;
    let kept = base_folder(&ready).join("view").join(POSITIONS_FILE);
    let written: Vec<Position> = read_table(&kept).unwrap();
    std::fs::remove_file(&kept).unwrap();
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "full"});
    let asked = ask(&ready, body).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    assert_eq!(read_table::<Position>(&kept).unwrap(), written);
    ready.work.app.stop().await;
}

async fn swept(ready: &Ready, objective: &str) -> String {
    let work = &ready.work;
    let mut body = grid_body(work.strategy);
    body["objective"] = json!(objective);
    let reply = post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().to_string();
    crate::sweep_trials::finished(&work.app, &id).await;
    id
}

async fn kept_by_legs(ready: &Ready, trial: Uuid, win_rate: f64) {
    sqlx::query(
        "update runs set metrics = (metrics - 'trades_counted' - 'legs') \
         || jsonb_build_object('win_rate', jsonb_build_object('value', $2::float8, 'n', 9, \
         'unit', 'ratio')) where id = $1",
    )
    .bind(trial)
    .bind(win_rate)
    .execute(&ready.work.app.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn a_sweep_never_ranks_a_trial_counted_by_legs_against_one_counted_by_positions() {
    let ready = ready().await;
    let id = swept(&ready, "win_rate").await;
    let trials = read(&ready, &format!("{SWEEPS}/{id}/trials?limit=100")).await;
    let items = trials.body["items"].as_array().unwrap();
    assert!(
        items
            .iter()
            .all(|item| item["trades_counted"] == "positions")
    );
    assert_eq!(trials.body["trades_counted"], json!(["positions"]));
    let legs: Uuid = items[0]["run_id"].as_str().unwrap().parse().unwrap();
    kept_by_legs(&ready, legs, 2.0).await;
    let sweep = read(&ready, &format!("{SWEEPS}/{id}")).await;
    let best = &sweep.body["best_trial"];
    assert_eq!(best["trades_counted"], "positions", "{best}");
    assert_ne!(best["run_id"], json!(legs));
    let sorted = format!("{SWEEPS}/{id}/trials?limit=100&sort=win_rate&order=desc");
    let sorted = read(&ready, &sorted).await;
    let units: Vec<&Value> = sorted.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["trades_counted"])
        .collect();
    assert_eq!(units.last(), Some(&&json!("legs")));
    assert_eq!(sorted.body["trades_counted"], json!(["legs", "positions"]));
    ready.work.app.stop().await;
}
