use crate::analyses::ask;
use crate::app::Reply;
use crate::attribution_follow::{settled, settled_ready};
use crate::isolation::{insert_run, insert_strategy};
use crate::limits::support::{Ready, Work, adjustment, create, queued, send};
use crate::run_delete::analysis;
use crate::strategy::{STRATEGIES, example_a};
use crate::sweep_job::swept;
use crate::walk_forward_held::plain_run;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub async fn removed(work: &Work, strategy: Uuid, query: &str) -> Reply {
    let path = format!("{STRATEGIES}/{strategy}{query}");
    work.app
        .call(Method::DELETE, &path, &work.owner, None)
        .await
}

pub async fn gone(work: &Work, strategy: Uuid) {
    let reply = removed(work, strategy, "?results=true").await;
    assert_eq!(reply.status, 204, "{}", reply.text);
}

pub async fn number(work: &Work, query: &'static str, strategy: Uuid) -> i64 {
    sqlx::query_scalar(query)
        .bind(strategy)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

async fn text(work: &Work, query: &'static str) -> Value {
    sqlx::query_scalar(query)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

async fn ledger(work: &Work) -> Value {
    text(
        work,
        "select coalesce(jsonb_agg(to_jsonb(l) order by id), '[]') from trial_ledger l",
    )
    .await
}

async fn family(work: &Work) -> Value {
    text(
        work,
        "select coalesce(jsonb_agg(to_jsonb(f) order by f.*), '[]') from family_trial_counts f",
    )
    .await
}

async fn daily_paths(work: &Work) -> Vec<String> {
    sqlx::query_scalar("select daily_path from trial_ledger order by id")
        .fetch_all(&work.app.pool)
        .await
        .unwrap()
}

fn user_folder(work: &Work, name: &str) -> PathBuf {
    let folder = format!("users/{}/{name}", work.owner_id);
    work.app.data_path().join(folder)
}

fn held_in(folder: &Path) -> usize {
    match folder.exists() {
        true => std::fs::read_dir(folder).unwrap().count(),
        false => 0,
    }
}

async fn shared(work: &Work, run: Uuid) {
    drop(work.app.user(&work.admin, "grace").await);
    let path = format!("/api/v1/runs/{run}/shares");
    let body = json!({"grantee_username": "grace"});
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
}

async fn swept_adjusted_shared_and_compared(ready: &Ready) -> Uuid {
    let work = &ready.work;
    assert_eq!(send(adjustment(ready, &work.owner, 1)).await.status, 201);
    settled(&work.app.pool, ready.run).await;
    shared(work, ready.run).await;
    let other = plain_run(ready, work.strategy, "2026-10-23", "2026-10-26").await;
    settled(&work.app.pool, other).await;
    let body = json!({"subject_kind": "compare", "subject_ids": [ready.run, other],
                      "kind": "full"});
    let compared = ask(ready, body).await;
    assert_eq!(compared.status, 202, "{}", compared.text);
    let id = compared.body["analysis_id"].as_str().unwrap();
    let folder = user_folder(work, "analyses").join(id);
    std::fs::create_dir_all(folder).unwrap();
    swept(ready).await
}

#[tokio::test]
async fn a_strategy_goes_with_every_run_and_sweep_of_it_and_its_trials_stay_counted() {
    let ready = settled_ready().await;
    let work = &ready.work;
    swept_adjusted_shared_and_compared(&ready).await;
    let beside = insert_strategy(&work.app, work.owner_id, "beside it").await;
    let kept = insert_run(&work.app, work.owner_id, beside, "kept").await;
    sqlx::query("update runs set results_bytes = 0 where id = $1")
        .bind(kept)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let (trials, counts) = (daily_paths(work).await.len(), family(work).await);
    assert_eq!(trials, 2 + 1 + 6);
    gone(work, work.strategy).await;
    for query in [
        "select count(*) from runs where strategy_id = $1",
        "select count(*) from sweeps where strategy_id = $1",
        "select count(*) from analyses where $1::uuid is not null",
        "select count(*) from shares where $1::uuid is not null",
        "select count(*) from run_adjustments where $1::uuid is not null",
        "select count(*) from jobs where kind = 'analysis' and status = 'queued' \
         and $1::uuid is not null",
    ] {
        assert_eq!(number(work, query, work.strategy).await, 0, "{query}");
    }
    for folder in ["runs", "sweeps", "analyses", ".deleted"] {
        assert_eq!(held_in(&user_folder(work, folder)), 0, "{folder}");
    }
    let paths = daily_paths(work).await;
    assert_eq!(paths.len(), trials);
    for path in paths {
        assert!(path.contains("/trials/"), "{path}");
        assert!(work.app.data_path().join(&path).is_file(), "{path}");
    }
    assert_eq!(family(work).await, counts);
    assert_eq!(
        number(work, "select count(*) from runs where id = $1", kept).await,
        1
    );
    let stored: (bool, bool) = sqlx::query_as(
        "select storage_bytes = 0, storage_known from user_storage where owner_id = $1",
    )
    .bind(work.owner_id)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(stored, (true, true));
    let hidden: (bool, bool, String) = sqlx::query_as(
        "select removed_at is not null, archived, name from strategies where id = $1",
    )
    .bind(work.strategy)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    let freed = format!("straddle (removed {})", work.strategy);
    assert_eq!(hidden, (true, true, freed));
    let body = json!({"name": "straddle", "spec": example_a()});
    let again = work
        .app
        .call(Method::POST, STRATEGIES, &work.owner, Some(body))
        .await;
    assert_eq!(again.status, 201, "{}", again.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_nothing_cites_any_more_is_deleted_outright() {
    let work = queued().await;
    let run = create(&work, &work.owner).await;
    assert_eq!(run.status, 202, "{}", run.text);
    let run = run.body["run_id"].as_str().unwrap();
    let cancel = format!("/api/v1/runs/{run}/cancel");
    let cancelled = work
        .app
        .call(Method::POST, &cancel, &work.owner, None)
        .await;
    assert_eq!(cancelled.status, 202, "{}", cancelled.text);
    gone(&work, work.strategy).await;
    for query in [
        "select count(*) from runs where strategy_id = $1",
        "select count(*) from strategies where id = $1",
        "select count(*) from strategy_versions where strategy_id = $1",
    ] {
        assert_eq!(number(&work, query, work.strategy).await, 0, "{query}");
    }
    let again = removed(&work, work.strategy, "?results=true").await;
    assert_eq!(again.status, 404, "{}", again.text);
    work.app.stop().await;
}

#[tokio::test]
async fn without_its_results_a_cited_strategy_is_refused_as_it_was() {
    let work = queued().await;
    insert_run(&work.app, work.owner_id, work.strategy, "October").await;
    for query in ["", "?results=false"] {
        let kept = removed(&work, work.strategy, query).await;
        assert_eq!(kept.status, 409, "{query}: {}", kept.text);
        assert_eq!(
            kept.body["error"]["message"],
            "a run, sweep, trial or hold-out cites this strategy: archive it instead"
        );
    }
    let unread = removed(&work, work.strategy, "?results=perhaps").await;
    assert_eq!(unread.status, 400, "{}", unread.text);
    let runs = "select count(*) from runs where strategy_id = $1";
    assert_eq!(number(&work, runs, work.strategy).await, 1);
    let unused = insert_strategy(&work.app, work.owner_id, "unused").await;
    let deleted = removed(&work, unused, "").await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let left = "select count(*) from strategies where id = $1";
    assert_eq!(number(&work, left, unused).await, 0);
    work.app.stop().await;
}

struct Kept {
    ledger: Value,
    folder: PathBuf,
}

async fn kept(ready: &Ready) -> Kept {
    let work = &ready.work;
    Kept {
        ledger: ledger(work).await,
        folder: run_folder(work.app.data_path(), work.owner_id, ready.run),
    }
}

async fn refused(ready: &Ready, before: &Kept, named: &[(&str, &str, &str)]) {
    let work = &ready.work;
    let reply = removed(work, work.strategy, "?results=true").await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "conflict");
    let (kind, name, why) = named[0];
    let message = error["message"].as_str().unwrap();
    let first = format!("the {kind} \"{name}\" stays: {why}");
    assert!(message.starts_with(&first), "{message}");
    let details: Vec<(&str, &str, &str)> = error["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|detail| {
            let of = |key: &str| detail[key].as_str().unwrap();
            assert!(of("id").parse::<Uuid>().is_ok());
            (of("kind"), of("name"), of("problem"))
        })
        .collect();
    assert_eq!(details, named);
    assert!(before.folder.is_dir());
    assert_eq!(ledger(work).await, before.ledger);
    assert_eq!(held_in(&user_folder(work, "trials")), 0);
    let path = format!("{STRATEGIES}/{}", work.strategy);
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    let run = "select count(*) from runs where id = $1";
    assert_eq!(number(work, run, ready.run).await, 1);
}

const HELD_OUT: &str = "this run is its strategy's hold-out spend";
const ANALYSED: &str = "the run's analysis is running: wait for it";
const THEIRS: &str =
    "another user's comparison cites this run: it goes when they delete their own run";
const GOING: &str = "the run has not ended: cancel it first";
const SWEEPING: &str = "the sweep has not ended: cancel it first";

#[tokio::test]
async fn a_run_that_stays_keeps_everything_and_is_named_with_its_reason() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let before = kept(&ready).await;
    let analysing = "update jobs set status = $1 where kind = 'analysis'";
    for status in ["running", "done"] {
        sqlx::query(analysing)
            .bind(status)
            .execute(&work.app.pool)
            .await
            .unwrap();
        if status == "running" {
            refused(&ready, &before, &[("run", "straddle", ANALYSED)]).await;
        }
    }
    drop(work.app.user(&work.admin, "grace").await);
    let grace: Uuid = sqlx::query_scalar("select id from users where username = 'grace'")
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let compared = analysis(work, grace, "compare", ready.run).await;
    refused(&ready, &before, &[("run", "straddle", THEIRS)]).await;
    assert!(compared.is_dir());
    sqlx::query("delete from analyses where owner_id = $1")
        .bind(grace)
        .execute(&work.app.pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at, \
         spent_at, spent_run_id) values ($1, $2, $3, '2026-10-26', '2026-10-28', now(), now(), $4)",
    )
    .bind(Uuid::now_v7())
    .bind(work.owner_id)
    .bind(work.strategy)
    .bind(ready.run)
    .execute(&work.app.pool)
    .await
    .unwrap();
    refused(&ready, &before, &[("run", "straddle", HELD_OUT)]).await;
    ready.work.app.stop().await;
}

#[tokio::test]
async fn every_sweep_and_run_that_stays_is_listed_sweeps_first() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let before = kept(&ready).await;
    let going = insert_run(&work.app, work.owner_id, work.strategy, "still going").await;
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(going)
        .execute(&work.app.pool)
        .await
        .unwrap();
    for (name, status) in [("the strike sweep", "queued"), ("", "running")] {
        sqlx::query(
            "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
             parameters, objective, run_fields, trials_total, trials_done, status) \
             values ($1, $2, $3, 1, 'grid', 'grid', '{}', 'net_pnl', $4, 1, 0, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(work.owner_id)
        .bind(work.strategy)
        .bind(json!({ "name": name }))
        .bind(status)
        .execute(&work.app.pool)
        .await
        .unwrap();
    }
    let named = [
        ("sweep", "the strike sweep", SWEEPING),
        ("sweep", "straddle, version 1", SWEEPING),
        ("run", "still going", GOING),
    ];
    refused(&ready, &before, &named).await;
    let reply = removed(work, work.strategy, "?results=true").await;
    let message = reply.body["error"]["message"].as_str().unwrap();
    assert!(message.ends_with("(and 2 more)"), "{message}");
    ready.work.app.stop().await;
}
