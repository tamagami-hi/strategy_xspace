use crate::app::{Auth, Reply};
use crate::attribution_follow::settled_ready;
use crate::commit_races::{BEHIND_A_ROW, until, watcher};
use crate::limits::support::{Ready, Work, setting};
use crate::runs::{RUNS, run_body};
use crate::strategy::{STRATEGIES, example_a};
use crate::strategy_delete::{gone, number, removed};
use crate::sweep_job::swept;
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use uuid::Uuid;

const RUNS_OF: &str = "select count(*) from runs where strategy_id = $1";

async fn call(work: &Work, auth: &Auth, method: Method, path: &str, body: Option<Value>) -> Reply {
    work.app.clock.advance(time::Duration::seconds(3));
    work.app.call(method, path, auth, body).await
}

async fn locked(work: &Work) -> String {
    let path = format!("{STRATEGIES}/{}/holdout", work.strategy);
    let body = json!({"from_date": "2026-10-29", "to_date": "2026-10-30"});
    let reply = call(work, &work.owner, Method::POST, &path, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["holdout_id"].as_str().unwrap().to_string()
}

fn spend_body() -> Value {
    json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "per_second",
        "bar_timeframe": null, "fill_model": "next_touch", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false,
    })
}

pub fn replay_body(strategy: Uuid) -> Value {
    json!({
        "date": "2026-10-26", "underlying": "NIFTY",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1, "fill_model": "next_touch",
            "capital_paise": null,
        },
    })
}

fn every_use(strategy: Uuid, holdout: &str) -> Vec<(Method, String, Option<Value>)> {
    let one = format!("{STRATEGIES}/{strategy}");
    let lock = json!({"from_date": "2026-11-02", "to_date": "2026-11-03"});
    vec![
        (Method::GET, one.clone(), None),
        (Method::GET, format!("{one}/versions/1"), None),
        (Method::PATCH, one.clone(), Some(json!({"archived": false}))),
        (
            Method::POST,
            format!("{one}/versions"),
            Some(json!({"spec": example_a()})),
        ),
        (
            Method::POST,
            format!("{one}/copy"),
            Some(json!({"grantee_username": "grace"})),
        ),
        (
            Method::POST,
            RUNS.to_string(),
            Some(run_body(strategy, "2026-10-26", "2026-10-28")),
        ),
        (Method::POST, SWEEPS.to_string(), Some(grid_body(strategy))),
        (
            Method::POST,
            format!("{SWEEPS}/walk-forward"),
            Some(walk_forward::body(strategy)),
        ),
        (
            Method::POST,
            "/api/v1/replays".to_string(),
            Some(replay_body(strategy)),
        ),
        (Method::GET, format!("{one}/holdout"), None),
        (Method::POST, format!("{one}/holdout"), Some(lock)),
        (
            Method::POST,
            format!("/api/v1/holdouts/{holdout}/spend"),
            Some(spend_body()),
        ),
        (Method::DELETE, one.clone(), None),
        (Method::DELETE, format!("{one}?results=true"), None),
    ]
}

async fn listed(work: &Work, auth: &Auth, query: &str) -> (usize, i64) {
    let path = format!("{STRATEGIES}{query}");
    let reply = call(work, auth, Method::GET, &path, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = reply.body["items"].as_array().unwrap().len();
    (items, reply.body["total"].as_i64().unwrap())
}

async fn row(work: &Work) -> Value {
    sqlx::query_scalar("select to_jsonb(s) from strategies s where id = $1")
        .bind(work.strategy)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn nothing_finds_a_hidden_strategy_for_its_owner_or_the_admin() {
    let ready = settled_ready().await;
    let work = &ready.work;
    drop(work.app.user(&work.admin, "grace").await);
    let holdout = locked(work).await;
    let opened = format!("{STRATEGIES}/{}", work.strategy);
    let read = call(work, &work.admin, Method::GET, &opened, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    let body = Some(replay_body(work.strategy));
    let replay = call(work, &work.owner, Method::POST, "/api/v1/replays", body).await;
    assert_eq!(replay.status, 201, "{}", replay.text);
    gone(work, work.strategy).await;
    let hidden = row(work).await;
    assert!(hidden["removed_at"].is_string(), "{hidden}");
    for (who, auth) in [("owner", &work.owner), ("admin", &work.admin)] {
        for (method, path, body) in every_use(work.strategy, &holdout) {
            let reply = call(work, auth, method.clone(), &path, body).await;
            let at = format!("{who}: {method} {path}: {}", reply.text);
            assert_eq!(reply.status, 404, "{at}");
            assert_eq!(reply.body["error"]["code"], "not_found", "{at}");
        }
    }
    let mine = format!("?archived=true&owner_id={}", work.owner_id);
    assert_eq!(listed(work, &work.owner, "?archived=true").await, (0, 0));
    assert_eq!(listed(work, &work.admin, &mine).await, (0, 0));
    assert_eq!(row(work).await, hidden);
    assert_eq!(number(work, RUNS_OF, work.strategy).await, 0);
    let held = "select count(*) from holdouts where strategy_id = $1";
    assert_eq!(number(work, held, work.strategy).await, 1);
    let path = "/api/v1/admin/audit?action=admin_opened";
    let audit = call(work, &work.admin, Method::GET, path, None).await;
    let items = audit.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{}", audit.text);
    assert_eq!(items[0]["target_id"], json!(work.strategy));
    assert_eq!(items[0]["target_name"], Value::Null, "{}", audit.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_copy_of_a_hidden_strategy_stays_its_receiver_s_and_names_its_giver() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    let path = format!("{STRATEGIES}/{}/copy", work.strategy);
    let body = json!({"grantee_username": "bob"});
    let given = call(work, &work.owner, Method::POST, &path, Some(body)).await;
    assert_eq!(given.status, 201, "{}", given.text);
    let copy = given.body["strategy_id"].as_str().unwrap();
    gone(work, work.strategy).await;
    let path = format!("{STRATEGIES}/{copy}");
    let read = call(work, &bob, Method::GET, &path, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(
        read.body["copied_from"],
        json!({"strategy_id": work.strategy, "version": 1, "owner_username": "ann"})
    );
    ready.work.app.stop().await;
}

async fn raced(ready: &Ready, path: &str, body: Value) {
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let mut removing = pool.begin().await.unwrap();
    sqlx::query("update strategies set removed_at = now() where id = $1")
        .bind(work.strategy)
        .execute(&mut *removing)
        .await
        .unwrap();
    let (reply, ()) = tokio::join!(
        call(work, &work.owner, Method::POST, path, Some(body)),
        async {
            until(&pool, BEHIND_A_ROW).await;
            removing.commit().await.unwrap();
        }
    );
    assert_eq!(reply.status, 404, "{path}: {}", reply.text);
    sqlx::query("update strategies set removed_at = null where id = $1")
        .bind(work.strategy)
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn work_asked_for_while_its_strategy_is_being_removed_is_not_found() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let holdout = locked(work).await;
    let strategy = work.strategy;
    let run = run_body(strategy, "2026-10-26", "2026-10-28");
    let spend = format!("/api/v1/holdouts/{holdout}/spend");
    let lock = format!("{STRATEGIES}/{strategy}/holdout");
    let dates = json!({"from_date": "2026-11-02", "to_date": "2026-11-03"});
    let walk = format!("{SWEEPS}/walk-forward");
    raced(&ready, RUNS, run).await;
    raced(&ready, SWEEPS, grid_body(strategy)).await;
    raced(&ready, &walk, walk_forward::body(strategy)).await;
    raced(&ready, &lock, dates).await;
    sqlx::query("update holdouts set from_date = '2026-10-27', to_date = '2026-10-28'")
        .execute(&work.app.pool)
        .await
        .unwrap();
    raced(&ready, &spend, spend_body()).await;
    assert_eq!(number(work, RUNS_OF, strategy).await, 1);
    let sweeps = "select count(*) from sweeps where strategy_id = $1";
    assert_eq!(number(work, sweeps, strategy).await, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_asked_for_first_is_seen_and_refuses_the_removal() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let mut asking = pool.begin().await.unwrap();
    sqlx::query("select 1 from strategies where id = $1 for share")
        .bind(work.strategy)
        .execute(&mut *asking)
        .await
        .unwrap();
    let (reply, ()) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(&pool, BEHIND_A_ROW).await;
        sqlx::query(
            "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, \
             date_to, data_mode, fill_model, status) values ($1, $2, $3, 1, 'just asked', \
             '2026-10-01', '2026-10-29', 'per_second', 'next_touch', 'queued')",
        )
        .bind(Uuid::now_v7())
        .bind(work.owner_id)
        .bind(work.strategy)
        .execute(&mut *asking)
        .await
        .unwrap();
        asking.commit().await.unwrap();
    });
    assert_eq!(reply.status, 409, "{}", reply.text);
    let message = reply.body["error"]["message"].as_str().unwrap();
    assert!(message.contains("just asked"), "{message}");
    assert_eq!(number(work, RUNS_OF, work.strategy).await, 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_removal_and_a_finishing_run_take_their_rows_in_one_order() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let mut finishing = pool.begin().await.unwrap();
    sqlx::query("update runs set status = status where id = $1")
        .bind(ready.run)
        .execute(&mut *finishing)
        .await
        .unwrap();
    let (reply, recorded) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(&pool, BEHIND_A_ROW).await;
        let recorded = sqlx::query(
            "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, \
             data_mode, source, run_id, daily_path) select $1, owner_id, strategy_id, \
             date_from, date_to, data_mode, 'run', id, 'absent.parquet' from runs where id = $2",
        )
        .bind(Uuid::now_v7())
        .bind(ready.run)
        .execute(&mut *finishing)
        .await;
        finishing.commit().await.unwrap();
        recorded
    });
    assert!(recorded.is_ok(), "{recorded:?}");
    assert_eq!(reply.status, 204, "{}", reply.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_deleted_meanwhile_is_passed_over_and_its_kept_series_is_untouched() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let (trial, daily): (Uuid, String) =
        sqlx::query_as("select id, daily_path from trial_ledger where run_id = $1")
            .bind(ready.run)
            .fetch_one(&pool)
            .await
            .unwrap();
    let data = work.app.data_path();
    let series = std::fs::read(data.join(daily)).unwrap();
    let kept = format!("users/{}/trials/{trial}.parquet", work.owner_id);
    std::fs::create_dir_all(data.join(&kept).parent().unwrap()).unwrap();
    std::fs::write(data.join(&kept), &series).unwrap();
    let mut deleting = pool.begin().await.unwrap();
    for statement in [
        "update trial_ledger set daily_path = $2 where run_id = $1",
        "delete from analyses where $1 = any(subject_ids) and $2 <> ''",
        "delete from runs where id = $1 and $2 <> ''",
    ] {
        sqlx::query(statement)
            .bind(ready.run)
            .bind(&kept)
            .execute(&mut *deleting)
            .await
            .unwrap();
    }
    let (reply, ()) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(&pool, BEHIND_A_ROW).await;
        deleting.commit().await.unwrap();
    });
    assert_eq!(reply.status, 204, "{}", reply.text);
    assert_eq!(std::fs::read(data.join(&kept)).unwrap(), series);
    assert!(row(work).await["removed_at"].is_string());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_queued_analysis_of_a_strategy_is_not_claimed_while_the_strategy_goes() {
    let ready = settled_ready().await;
    let work = &ready.work;
    setting(work, "max_analysis_jobs", json!(2)).await;
    swept(&ready).await;
    let queued = "select count(*) from jobs where kind = 'analysis' and status = 'queued' \
                  and $1::uuid is not null";
    assert_eq!(number(work, queued, work.strategy).await, 2);
    let pool = watcher(&work.app).await;
    let mut holding = pool.begin().await.unwrap();
    sqlx::query("update runs set status = status where id = $1")
        .bind(ready.run)
        .execute(&mut *holding)
        .await
        .unwrap();
    let (reply, claimed) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(&pool, BEHIND_A_ROW).await;
        let now = work.app.clock.now();
        let claimed = queue::claim(&pool, &[Kind::Analysis], "a worker", now).await;
        holding.commit().await.unwrap();
        claimed.unwrap()
    });
    assert_eq!(claimed, None);
    assert_eq!(reply.status, 204, "{}", reply.text);
    ready.work.app.stop().await;
}
