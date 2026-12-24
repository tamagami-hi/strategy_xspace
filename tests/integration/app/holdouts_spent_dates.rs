use crate::app::Reply;
use crate::copies::support::{copied_id, copy};
use crate::holdouts::spend_body;
use crate::strategy::STRATEGIES;
use crate::sweeps::{Held, held};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::time::Duration as Wait;
use uuid::Uuid;

const FROM: &str = "2026-10-27";
const TO: &str = "2026-10-28";
const EXCLUSION_VIOLATION: &str = "23P01";
const INSERT: &str = "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at) \
     select $1, owner_id, id, $3::date, $4::date, now() from strategies where id = $2";
const SPEND: &str = "update holdouts set spent_at = now() where strategy_id = $1";

async fn lock(held: &Held, strategy: Uuid, from: &str, to: &str) -> Reply {
    let path = format!("{STRATEGIES}/{strategy}/holdout");
    let body = json!({"from_date": from, "to_date": to});
    held.app
        .call(Method::POST, &path, &held.ann, Some(body))
        .await
}

async fn spend(held: &Held, holdout: &str) -> Reply {
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    held.app
        .call(Method::POST, &path, &held.ann, Some(spend_body()))
        .await
}

async fn spent(held: &Held, from: &str, to: &str) -> (String, Uuid) {
    let locked = lock(held, held.strategy, from, to).await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    let holdout = locked.body["holdout_id"].as_str().unwrap().to_string();
    let reply = spend(held, &holdout).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    (holdout, run)
}

async fn run_ended(held: &Held, run: Uuid, status: &str) {
    sqlx::query("update runs set status = $2, finished_at = now() where id = $1")
        .bind(run)
        .bind(status)
        .execute(&held.app.pool)
        .await
        .unwrap();
}

async fn insert(
    connection: &mut PgConnection,
    strategy: Uuid,
    from: &str,
    to: &str,
) -> Result<(), String> {
    sqlx::query(INSERT)
        .bind(Uuid::now_v7())
        .bind(strategy)
        .bind(from)
        .bind(to)
        .execute(connection)
        .await
        .map(|_| ())
        .map_err(|error| {
            let error = error.into_database_error().unwrap();
            error.code().unwrap().to_string()
        })
}

fn refused(reply: &Reply, holdout: &str, run: Uuid) {
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "holdout_spent");
    let message = reply.body["error"]["message"].as_str().unwrap();
    for named in [FROM, TO, "spent", "the last look"] {
        assert!(message.contains(named), "{message}");
    }
    let expected = json!([{
        "holdout_id": holdout, "from_date": FROM, "to_date": TO, "spent_run_id": run,
    }]);
    assert_eq!(reply.body["error"]["details"], expected, "{}", reply.text);
}

#[tokio::test]
async fn spent_dates_are_never_locked_again_and_the_days_beside_them_are() {
    let held = held().await;
    let (holdout, run) = spent(&held, FROM, TO).await;
    let shared = [
        (FROM, TO),
        (FROM, FROM),
        ("2026-10-26", FROM),
        (TO, "2026-10-29"),
        ("2026-10-01", "2026-10-30"),
    ];
    for (from, to) in shared {
        refused(&lock(&held, held.strategy, from, to).await, &holdout, run);
    }
    run_ended(&held, run, "done").await;
    refused(&lock(&held, held.strategy, FROM, TO).await, &holdout, run);
    let after = lock(&held, held.strategy, "2026-10-29", "2026-10-30").await;
    assert_eq!(after.status, 201, "{}", after.text);
    sqlx::query(SPEND)
        .bind(held.strategy)
        .execute(&held.app.pool)
        .await
        .unwrap();
    let before = lock(&held, held.strategy, "2026-10-20", "2026-10-26").await;
    assert_eq!(before.status, 201, "{}", before.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_spend_whose_run_failed_or_was_cancelled_keeps_its_dates_spent() {
    let held = held().await;
    let (holdout, run) = spent(&held, FROM, TO).await;
    for status in ["failed", "cancelled"] {
        run_ended(&held, run, status).await;
        refused(&lock(&held, held.strategy, FROM, TO).await, &holdout, run);
    }
    let path = format!("/api/v1/runs/{run}");
    let kept = held.app.call(Method::DELETE, &path, &held.ann, None).await;
    assert_eq!(kept.status, 409, "{}", kept.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_lock_over_two_spent_hold_outs_names_both() {
    let held = held().await;
    spent(&held, FROM, TO).await;
    let query = "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at, \
                 spent_at) select $1, owner_id, id, '2026-10-20', '2026-10-21', now(), now() \
                 from strategies where id = $2";
    sqlx::query(query)
        .bind(Uuid::now_v7())
        .bind(held.strategy)
        .execute(&held.app.pool)
        .await
        .unwrap();
    let reply = lock(&held, held.strategy, "2026-10-01", "2026-10-30").await;
    assert_eq!(
        reply.body["error"]["code"], "holdout_spent",
        "{}",
        reply.text
    );
    let details = reply.body["error"]["details"].as_array().unwrap();
    let dates: Vec<&Value> = details.iter().map(|each| &each["from_date"]).collect();
    assert_eq!(dates, ["2026-10-20", FROM], "{}", reply.text);
    let message = reply.body["error"]["message"].as_str().unwrap();
    assert!(message.contains("(and 1 more)"), "{message}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_copy_is_a_family_of_its_own_and_locks_the_same_dates() {
    let held = held().await;
    spent(&held, FROM, TO).await;
    let given = copy(&held.app, &held.ann, held.strategy, "ann", None).await;
    assert_eq!(given.status, 201, "{}", given.text);
    let own = lock(&held, copied_id(&given), FROM, TO).await;
    assert_eq!(own.status, 201, "{}", own.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_family_with_a_spent_hold_out_is_never_removed_and_a_hidden_one_locks_nothing() {
    let held = held().await;
    let (_, run) = spent(&held, FROM, TO).await;
    run_ended(&held, run, "done").await;
    let path = format!("{STRATEGIES}/{}", held.strategy);
    for path in [path.clone(), format!("{path}?results=true")] {
        let reply = held.app.call(Method::DELETE, &path, &held.ann, None).await;
        assert_eq!(reply.status, 409, "{}", reply.text);
    }
    sqlx::query("update strategies set removed_at = now() where id = $1")
        .bind(held.strategy)
        .execute(&held.app.pool)
        .await
        .unwrap();
    let gone = lock(&held, held.strategy, FROM, TO).await;
    assert_eq!(gone.status, 404, "{}", gone.text);
    held.app.stop().await;
}

#[tokio::test]
async fn the_database_itself_refuses_a_lock_that_meets_a_spend_not_yet_committed() {
    let held = held().await;
    let pool = &held.app.pool;
    insert(&mut pool.acquire().await.unwrap(), held.strategy, FROM, TO)
        .await
        .unwrap();
    let mut spending = pool.begin().await.unwrap();
    sqlx::query(SPEND)
        .bind(held.strategy)
        .execute(&mut *spending)
        .await
        .unwrap();
    let (strategy, other) = (held.strategy, pool.clone());
    let locking = tokio::spawn(async move {
        let mut connection = other.acquire().await.unwrap();
        insert(&mut connection, strategy, TO, "2026-10-30").await
    });
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert!(!locking.is_finished());
    spending.commit().await.unwrap();
    assert_eq!(locking.await.unwrap(), Err(EXCLUSION_VIOLATION.to_string()));
    let mut connection = pool.acquire().await.unwrap();
    let beside = insert(&mut connection, held.strategy, "2026-10-29", "2026-10-30").await;
    assert_eq!(beside, Ok(()));
    drop(connection);
    held.app.stop().await;
}

#[tokio::test]
async fn two_locks_at_the_same_moment_over_spent_dates_are_both_refused() {
    let held = held().await;
    let (holdout, run) = spent(&held, FROM, TO).await;
    let (one, other) = tokio::join!(
        lock(&held, held.strategy, FROM, TO),
        lock(&held, held.strategy, TO, "2026-10-30")
    );
    refused(&one, &holdout, run);
    refused(&other, &holdout, run);
    let rows: i64 = sqlx::query_scalar("select count(*) from holdouts")
        .fetch_one(&held.app.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    held.app.stop().await;
}
