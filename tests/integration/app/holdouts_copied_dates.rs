use crate::app::{Auth, Reply};
use crate::copies::support::{copied_id, copy};
use crate::db::TestDatabase;
use crate::holdouts::{FROM, TO};
use crate::holdouts_spent_dates::{Dates, EXCLUSION_VIOLATION, SPEND, insert, lock_as, spent};
use crate::strategy::STRATEGIES;
use crate::sweeps::{Held, held};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration as Wait;
use uuid::Uuid;

const BY_ITS_ORIGINAL: &str = "these dates overlap a hold-out from 2026-10-27 to 2026-10-28, \
     already spent by a strategy this copy came from: a hold-out is spent once, so choose dates \
     outside it";
const SPENT_ROW: &str = "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, \
     locked_at, spent_at) select $1, owner_id, id, $3::date, $4::date, now(), now() \
     from strategies where id = $2";
const LINE: &str = "select copied_line from strategies where id = $1";
const STRATEGY: &str = "insert into strategies (id, owner_id, name, latest_version, archived, \
     copied_from_strategy_id, copied_from_version) values ($1, $2, $3, 1, false, $4, 1)";

pub async fn given(held: &Held, giver: &Auth, source: Uuid, receiver: &str) -> Uuid {
    let reply = copy(&held.app, giver, source, receiver, None).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    copied_id(&reply)
}

pub async fn spent_row(held: &Held, strategy: Uuid, (from, to): Dates<'_>) {
    sqlx::query(SPENT_ROW)
        .bind(Uuid::now_v7())
        .bind(strategy)
        .bind(from)
        .bind(to)
        .execute(&held.app.pool)
        .await
        .unwrap();
}

pub fn dates_alone(from: &str, to: &str) -> Value {
    json!({"holdout_id": null, "from_date": from, "to_date": to, "spent_run_id": null})
}

pub fn refused_by_dates_alone(reply: &Reply) {
    assert_eq!(reply.status, 409, "{}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "holdout_spent", "{}", reply.text);
    assert_eq!(error["message"], BY_ITS_ORIGINAL, "{}", reply.text);
    assert_eq!(error["details"], json!([dates_alone(FROM, TO)]));
}

#[tokio::test]
async fn a_copy_is_refused_the_dates_its_original_spent_and_locks_the_days_beside_them() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    spent(&held, FROM, TO).await;
    let copied = given(&held, &held.ann, held.strategy, "bob").await;
    for dates in [(FROM, TO), ("2026-10-01", FROM), (TO, "2026-10-30")] {
        refused_by_dates_alone(&lock_as(&held, &bob, copied, dates).await);
    }
    let beside = lock_as(&held, &bob, copied, ("2026-10-29", "2026-10-30")).await;
    assert_eq!(beside.status, 201, "{}", beside.text);
    held.app.stop().await;
}

#[tokio::test]
async fn the_refusal_reaches_up_the_line_past_a_deleted_copy_and_names_nobody() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    let cara = held.app.user(&held.admin, "cara").await;
    let between = given(&held, &held.ann, held.strategy, "bob").await;
    let last = given(&held, &bob, between, "cara").await;
    let (holdout, run) = spent(&held, FROM, TO).await;
    let near = lock_as(&held, &bob, between, (FROM, TO)).await;
    refused_by_dates_alone(&near);
    let path = format!("{STRATEGIES}/{between}");
    let deleted = held.app.call(Method::DELETE, &path, &bob, None).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let far = lock_as(&held, &cara, last, (FROM, TO)).await;
    refused_by_dates_alone(&far);
    assert_eq!(far.body["error"], near.body["error"]);
    let ids = [held.strategy, between, run].map(|id| id.to_string());
    let named = ["ann", "bob", "swept", "the last look", &holdout];
    for hidden in named.into_iter().chain(ids.iter().map(String::as_str)) {
        assert!(!far.text.contains(hidden), "{hidden}: {}", far.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn an_original_no_route_finds_any_more_still_binds_its_copy() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    spent(&held, FROM, TO).await;
    let copied = given(&held, &held.ann, held.strategy, "bob").await;
    sqlx::query("update strategies set removed_at = now(), archived = true where id = $1")
        .bind(held.strategy)
        .execute(&held.app.pool)
        .await
        .unwrap();
    refused_by_dates_alone(&lock_as(&held, &bob, copied, (FROM, TO)).await);
    held.app.stop().await;
}

#[tokio::test]
async fn another_user_s_spend_binds_neither_the_original_nor_the_copies_of_others() {
    let held = held().await;
    let cara = held.app.user(&held.admin, "cara").await;
    drop(held.app.user(&held.admin, "bob").await);
    let spending = given(&held, &held.ann, held.strategy, "bob").await;
    let own = given(&held, &held.ann, held.strategy, "ann").await;
    let theirs = given(&held, &held.ann, held.strategy, "cara").await;
    spent_row(&held, spending, (FROM, TO)).await;
    for (owner, free) in [
        (&held.ann, held.strategy),
        (&held.ann, own),
        (&cara, theirs),
    ] {
        let reply = lock_as(&held, owner, free, (FROM, TO)).await;
        assert_eq!(reply.status, 201, "{}", reply.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn a_copy_s_own_spent_hold_out_is_named_first_and_shared_dates_are_told_once() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    let cara = held.app.user(&held.admin, "cara").await;
    let first = given(&held, &held.ann, held.strategy, "cara").await;
    let last = given(&held, &cara, first, "bob").await;
    for above in [first, held.strategy] {
        spent_row(&held, above, ("2026-10-01", "2026-10-05")).await;
    }
    spent_row(&held, last, ("2026-10-20", "2026-10-21")).await;
    let reply = lock_as(&held, &bob, last, ("2026-10-01", "2026-10-30")).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    let details = reply.body["error"]["details"].as_array().unwrap();
    assert_eq!(details.len(), 2, "{}", reply.text);
    assert_eq!(details[0]["from_date"], "2026-10-20");
    assert!(details[0]["holdout_id"].is_string(), "{}", reply.text);
    assert_eq!(details[1], dates_alone("2026-10-01", "2026-10-05"));
    let message = reply.body["error"]["message"].as_str().unwrap();
    let own = "this strategy's hold-out from 2026-10-20 to 2026-10-21 (and 1 more)";
    assert!(message.contains(own), "{message}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_copy_s_lock_waits_for_its_original_s_spend_not_yet_committed() {
    let held = held().await;
    let own = given(&held, &held.ann, held.strategy, "ann").await;
    let pool = &held.app.pool;
    let mut connection = pool.acquire().await.unwrap();
    insert(&mut connection, held.strategy, FROM, TO)
        .await
        .unwrap();
    drop(connection);
    let mut spending = pool.begin().await.unwrap();
    sqlx::query(SPEND)
        .bind(held.strategy)
        .execute(&mut *spending)
        .await
        .unwrap();
    let other = pool.clone();
    let locking = tokio::spawn(async move {
        let mut connection = other.acquire().await.unwrap();
        insert(&mut connection, own, TO, "2026-10-30").await
    });
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert!(!locking.is_finished());
    spending.commit().await.unwrap();
    assert_eq!(locking.await.unwrap(), Err(EXCLUSION_VIOLATION.to_string()));
    held.app.stop().await;
}

async fn strategy_row(pool: &PgPool, owner: Uuid, name: &str, source: Option<Uuid>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(STRATEGY)
        .bind(id)
        .bind(owner)
        .bind(name)
        .bind(source)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn line_of(pool: &PgPool, strategy: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar(LINE)
        .bind(strategy)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn copies_made_before_the_migration_get_the_line_their_rows_still_tell() {
    let (database, pool) = TestDatabase::migrated().await;
    for undone in [
        "drop trigger strategies_copied_line on strategies",
        "drop function strategies_keep_copied_line()",
        "alter table strategies drop column copied_line",
        "delete from _sqlx_migrations where version = 28",
    ] {
        sqlx::query(undone).execute(&pool).await.unwrap();
    }
    let owner = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, 'ann', 'ann@strategyspace.test', 'user', 'argon2id-hash', false, true)",
    )
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    let first = strategy_row(&pool, owner, "first", None).await;
    let second = strategy_row(&pool, owner, "second", Some(first)).await;
    let third = strategy_row(&pool, owner, "third", Some(second)).await;
    let gone = Uuid::now_v7();
    let orphan = strategy_row(&pool, owner, "orphan", Some(gone)).await;
    let migrated = ssp_app::db::connect_and_migrate(&database.url).await;
    assert!(migrated.is_ok(), "{:?}", migrated.as_ref().err());
    migrated.unwrap().close().await;
    let previous = strategy_row(&pool, owner, "by the previous release", Some(third)).await;
    assert_eq!(line_of(&pool, first).await, Vec::<Uuid>::new());
    assert_eq!(line_of(&pool, second).await, [first]);
    assert_eq!(line_of(&pool, third).await, [second, first]);
    assert_eq!(line_of(&pool, orphan).await, [gone]);
    assert_eq!(line_of(&pool, previous).await, [third, second, first]);
    database.drop(Some(pool)).await;
}
