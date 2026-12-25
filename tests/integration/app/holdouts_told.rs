use crate::app::{Auth, Reply};
use crate::holdouts::{FROM, TO};
use crate::holdouts_copied_locks::{done, given, lock, locked, spend};
use crate::limits::support::{Work, ready};
use crate::strategy::STRATEGIES;

use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

async fn read(work: &Work, auth: &Auth, strategy: Uuid) -> Reply {
    let path = format!("{STRATEGIES}/{strategy}");
    let reply = work.app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply
}

fn told(strategy: Uuid, name: &str, from: &str, to: &str) -> Value {
    json!({"strategy_id": strategy, "strategy_name": name, "from_date": from, "to_date": to})
}

#[tokio::test]
async fn a_strategy_tells_its_owner_every_lock_that_holds_it() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let copied = given(work, ann, work.strategy, "ann").await;
    let other = given(work, ann, work.strategy, "ann").await;
    let none = read(work, ann, work.strategy).await;
    assert_eq!(none.body["locked_holdouts"], json!([]), "{}", none.text);
    let first = locked(work, ann, copied).await;
    let later = lock(work, ann, work.strategy, "2026-10-29", "2026-10-30").await;
    assert_eq!(later.status, 201, "{}", later.text);
    let by_the_copy = told(copied, "straddle (copy)", FROM, TO);
    let by_the_original = told(work.strategy, "straddle", "2026-10-29", "2026-10-30");
    for strategy in [work.strategy, copied, other] {
        let reply = read(work, ann, strategy).await;
        let both = json!([by_the_copy, by_the_original]);
        assert_eq!(reply.body["locked_holdouts"], both, "{}", reply.text);
    }
    assert_eq!(spend(work, ann, &first).await.status, 202);
    let after = read(work, ann, other).await;
    let left = json!([by_the_original]);
    assert_eq!(after.body["locked_holdouts"], left, "{}", after.text);
    sqlx::query("update strategies set removed_at = now(), archived = true where id = $1")
        .bind(work.strategy)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let removed = read(work, ann, other).await;
    assert_eq!(removed.body["locked_holdouts"], json!([]));
    done(ready).await;
}

#[tokio::test]
async fn no_lock_is_told_to_another_user_nor_to_the_admin_who_opens_a_strategy() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let bob = work.app.user(&work.admin, "bob").await;
    let theirs = given(work, ann, work.strategy, "bob").await;
    let back = given(work, &bob, theirs, "ann").await;
    locked(work, ann, work.strategy).await;
    let reply = read(work, &bob, theirs).await;
    assert_eq!(reply.body["locked_holdouts"], json!([]), "{}", reply.text);
    let reply = lock(work, &bob, theirs, "2026-10-29", "2026-10-30").await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let own = json!([told(work.strategy, "straddle", FROM, TO)]);
    for strategy in [work.strategy, back] {
        let reply = read(work, ann, strategy).await;
        assert_eq!(reply.body["locked_holdouts"], own, "{}", reply.text);
    }
    let opened = read(work, &work.admin, work.strategy).await;
    assert!(opened.body.get("locked_holdouts").is_some());
    assert_eq!(opened.body["locked_holdouts"], Value::Null);
    let path = format!("{STRATEGIES}/{}", work.strategy);
    let body = Some(json!({"archived": false}));
    let changed = work.app.call(Method::PATCH, &path, ann, body).await;
    assert_eq!(changed.body["locked_holdouts"], own, "{}", changed.text);
    done(ready).await;
}
