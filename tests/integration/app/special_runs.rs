use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::{RUNS, post_run, run_body};
use crate::special_sessions::{entered, muhurat};
use crate::strategy::{create, edited};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use std::path::Path;
use uuid::Uuid;

struct World {
    app: TestApp,
    ann: Auth,
    strategy: Uuid,
}

async fn world() -> World {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples");
    let root = archive.to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let special = entered(&app, &admin, muhurat("2026-10-26")).await;
    assert_eq!(special.status, 201, "{}", special.text);
    let ann = app.user(&admin, "ann").await;
    let spec = edited(|spec| spec["timing"]["entry"]["at"] = json!("11:42:00"));
    let created = create(&app, &ann, "late straddle", spec).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let strategy = created.body["id"].as_str().unwrap().parse().unwrap();
    World { app, ann, strategy }
}

async fn ran(world: &World, choice: Option<&str>) -> Uuid {
    let mut body = run_body(world.strategy, "2026-10-26", "2026-10-28");
    if let Some(choice) = choice {
        body["special_sessions"] = json!(choice);
    }
    let reply = post_run(&world.app, &world.ann, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&world.app, run).await, ("done".to_string(), None));
    run
}

async fn read(world: &World, path: &str) -> Value {
    let reply = world.app.call(Method::GET, path, &world.ann, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

async fn days(world: &World, run: Uuid) -> Vec<(String, bool, Value)> {
    let body = read(world, &format!("{RUNS}/{run}/daily")).await;
    body["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| {
            let date = day["date"].as_str().unwrap().to_string();
            (
                date,
                day["kept"].as_bool().unwrap(),
                day["removed_by"].clone(),
            )
        })
        .collect()
}

async fn record(world: &World, run: Uuid) -> Value {
    let owner = caller_of(&world.app, "ann").await.id;
    let folder = run_folder(world.app.data_path(), owner, run);
    serde_json::from_slice(&std::fs::read(folder.join("run.json")).unwrap()).unwrap()
}

#[tokio::test]
async fn a_run_over_a_special_session_trades_it_under_include_and_leaves_it_out_under_leave_out() {
    let world = world().await;
    let included = ran(&world, None).await;
    let left_out = ran(&world, Some("leave_out")).await;
    let read_back = read(&world, &format!("{RUNS}/{included}")).await;
    assert_eq!(read_back["special_sessions"], "include");
    let read_back = read(&world, &format!("{RUNS}/{left_out}")).await;
    assert_eq!(read_back["special_sessions"], "leave_out");
    let traded = ("2026-10-26".to_string(), true, Value::Null);
    let next = ("2026-10-28".to_string(), true, Value::Null);
    assert_eq!(days(&world, included).await, [traded, next.clone()]);
    let named = ("2026-10-26".to_string(), false, json!("special_sessions"));
    assert_eq!(days(&world, left_out).await, [named, next]);
    let special = record(&world, included).await;
    assert_eq!(special["special_days"], json!(["2026-10-26"]));
    assert_eq!(
        special["rows"]["special_sessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let stored: Vec<String> =
        sqlx::query_scalar("select special_sessions from runs order by created_at")
            .fetch_all(&world.app.pool)
            .await
            .unwrap();
    assert_eq!(stored, ["include", "leave_out"]);
    world.app.stop().await;
}

#[tokio::test]
async fn a_view_s_choice_re_reads_the_run_without_a_rerun_and_is_a_view_of_its_own() {
    let world = world().await;
    let run = ran(&world, None).await;
    let path = format!("{RUNS}/{run}/adjustments");
    let asked = |choice: &str| json!({ "settings": {}, "special_sessions": choice });
    let call = |body: Value| world.app.call(Method::POST, &path, &world.ann, Some(body));
    let leave = call(asked("leave_out")).await;
    assert_eq!(leave.status, 201, "{}", leave.text);
    assert_eq!(leave.body["special_sessions"], "leave_out");
    assert_eq!(leave.body["settings"].get("special_sessions"), None);
    let named = ("2026-10-26".to_string(), false, json!("special_sessions"));
    assert_eq!(days(&world, run).await[0], named);
    let include = call(asked("include")).await;
    assert_eq!(include.status, 201, "{}", include.text);
    assert_ne!(include.body["adjustment_id"], leave.body["adjustment_id"]);
    assert!(days(&world, run).await[0].1);
    let repeated = call(asked("leave_out")).await;
    assert_eq!(repeated.status, 200, "{}", repeated.text);
    assert_eq!(repeated.body["adjustment_id"], leave.body["adjustment_id"]);
    let listed = read(&world, &path).await;
    let choices: Vec<&str> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["special_sessions"].as_str().unwrap())
        .collect();
    assert_eq!(choices, ["leave_out", "include"]);
    let refused = call(json!({ "settings": {}, "special_sessions": "sometimes" })).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    let jobs: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'builder_run'")
        .fetch_one(&world.app.pool)
        .await
        .unwrap();
    assert_eq!(jobs, 1);
    world.app.stop().await;
}

#[tokio::test]
async fn a_sweep_keeps_its_choice_in_its_own_column_and_each_trial_s() {
    let world = world().await;
    let mut body = grid_body(world.strategy);
    body["special_sessions"] = json!("leave_out");
    let reply = post(&world.app, &world.ann, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap();
    let sweep = read(&world, &format!("{SWEEPS}/{id}")).await;
    assert_eq!(sweep["special_sessions"], "leave_out");
    assert_eq!(sweep["run_fields"].get("special_sessions"), None);
    let trials: Vec<String> = sqlx::query_scalar(
        "select distinct special_sessions from runs where sweep_id = $1::text::uuid",
    )
    .bind(id)
    .fetch_all(&world.app.pool)
    .await
    .unwrap();
    assert_eq!(trials, ["leave_out"]);
    world.app.stop().await;
}

#[tokio::test]
async fn rows_written_by_the_previous_release_read_as_include() {
    let world = world().await;
    let owner = caller_of(&world.app, "ann").await.id;
    let (run, sweep) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, date_to, \
         data_mode, fill_model, status) values ($1, $2, $3, 1, 'older', '2026-10-26', \
         '2026-10-28', 'per_second', 'next_touch', 'queued')",
    )
    .bind(run)
    .bind(owner)
    .bind(world.strategy)
    .execute(&world.app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, objective, run_fields, trials_total, trials_done, status) values ($1, $2, \
         $3, 1, 'grid', 'grid', '{}', 'net_pnl', '{}', 0, 0, 'queued')",
    )
    .bind(sweep)
    .bind(owner)
    .bind(world.strategy)
    .execute(&world.app.pool)
    .await
    .unwrap();
    assert_eq!(
        read(&world, &format!("{RUNS}/{run}")).await["special_sessions"],
        "include"
    );
    assert_eq!(
        read(&world, &format!("{SWEEPS}/{sweep}")).await["special_sessions"],
        "include"
    );
    let done = ran(&world, None).await;
    let path = format!("{RUNS}/{done}/adjustments");
    let body = json!({ "settings": { "weekdays": ["mon"] } });
    let made = world
        .app
        .call(Method::POST, &path, &world.ann, Some(body))
        .await;
    assert_eq!(made.status, 201, "{}", made.text);
    assert_eq!(made.body["special_sessions"], "include");
    let stored: Vec<u8> =
        sqlx::query_scalar("select settings_hash from run_adjustments where id = $1::text::uuid")
            .bind(made.body["adjustment_id"].as_str().unwrap())
            .fetch_one(&world.app.pool)
            .await
            .unwrap();
    let canonical = made.body["settings"].to_string();
    let hashed = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, canonical.as_bytes());
    assert_eq!(
        stored,
        hashed.as_ref(),
        "a view's hash is the previous release's"
    );
    world.app.stop().await;
}

async fn column(world: &World, sql: &'static str, id: &str) -> Vec<String> {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_all(&world.app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_walk_forward_and_a_hold_out_keep_the_choice_they_were_given() {
    let world = world().await;
    let mut walk = crate::walk_forward::body(world.strategy);
    walk["special_sessions"] = json!("leave_out");
    let path = "/api/v1/sweeps/walk-forward";
    let walked = world
        .app
        .call(Method::POST, path, &world.ann, Some(walk))
        .await;
    assert_eq!(walked.status, 202, "{}", walked.text);
    let id = walked.body["sweep_id"].as_str().unwrap();
    let sql = "select special_sessions from sweeps where id = $1::text::uuid";
    assert_eq!(column(&world, sql, id).await, ["leave_out"]);
    let sql = "select distinct special_sessions from runs where sweep_id = $1::text::uuid";
    assert_eq!(column(&world, sql, id).await, ["leave_out"]);
    let lock = format!("/api/v1/strategies/{}/holdout", world.strategy);
    let range = json!({"from_date": "2026-10-19", "to_date": "2026-10-20"});
    let locked = world
        .app
        .call(Method::POST, &lock, &world.ann, Some(range))
        .await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    let spend = format!(
        "/api/v1/holdouts/{}/spend",
        locked.body["holdout_id"].as_str().unwrap()
    );
    let body = json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "per_second",
        "bar_timeframe": null, "fill_model": "next_touch", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false,
        "special_sessions": "leave_out",
    });
    let spent = world
        .app
        .call(Method::POST, &spend, &world.ann, Some(body))
        .await;
    assert_eq!(spent.status, 202, "{}", spent.text);
    let run = spent.body["run_id"].as_str().unwrap();
    let sql = "select special_sessions from runs where id = $1::text::uuid";
    assert_eq!(column(&world, sql, run).await, ["leave_out"]);
    world.app.stop().await;
}
