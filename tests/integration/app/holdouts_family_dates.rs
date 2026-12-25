use crate::app::Reply;
use crate::holdouts::{FROM, TO};
use crate::holdouts_copied_dates::{given, refused_by_dates_alone, spent_row};
use crate::holdouts_spent_dates::{
    Dates, EXCLUSION_VIOLATION, SPEND, insert, lock_as, spent, spent_as,
};
use crate::strategy::STRATEGIES;
use crate::sweeps::held;
use reqwest::Method;
use serde_json::json;
use std::time::Duration as Wait;
use uuid::Uuid;

const LATER: Dates<'static> = ("2026-10-21", "2026-10-22");

fn refused_by_own(reply: &Reply, name: &str, dates: Dates<'_>, (holdout, run): &(String, Uuid)) {
    assert_eq!(reply.status, 409, "{}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "holdout_spent", "{}", reply.text);
    let (from, to) = dates;
    let message = format!(
        "these dates overlap a hold-out from {from} to {to}, already spent by your strategy \
         \"{name}\", of the same family of copies, on the run \"the last look\": a hold-out is \
         spent once, so choose dates outside it"
    );
    assert_eq!(error["message"], message, "{}", reply.text);
    let expected = json!([{
        "holdout_id": holdout, "from_date": from, "to_date": to, "spent_run_id": run,
    }]);
    assert_eq!(error["details"], expected, "{}", reply.text);
}

#[tokio::test]
async fn dates_a_copy_spends_are_spent_for_its_original_and_its_other_copies() {
    let held = held().await;
    let ann = &held.ann;
    let spending = given(&held, ann, held.strategy, "ann").await;
    let other = given(&held, ann, held.strategy, "ann").await;
    let below_it = given(&held, ann, spending, "ann").await;
    let below_the_other = given(&held, ann, other, "ann").await;
    let by = spent_as(&held, ann, spending, (FROM, TO)).await;
    for bound in [held.strategy, other, below_it, below_the_other] {
        for dates in [(FROM, TO), ("2026-10-01", FROM), (TO, "2026-10-30")] {
            let reply = lock_as(&held, ann, bound, dates).await;
            refused_by_own(&reply, "swept (copy)", (FROM, TO), &by);
        }
        let beside = lock_as(&held, ann, bound, ("2026-10-29", "2026-10-30")).await;
        assert_eq!(beside.status, 201, "{}", beside.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn an_original_s_spend_is_named_to_its_own_user_s_copy() {
    let held = held().await;
    let by = spent(&held, FROM, TO).await;
    let copied = given(&held, &held.ann, held.strategy, "ann").await;
    let reply = lock_as(&held, &held.ann, copied, (FROM, TO)).await;
    refused_by_own(&reply, "swept", (FROM, TO), &by);
    held.app.stop().await;
}

#[tokio::test]
async fn copies_another_user_makes_bind_their_own_family_and_tell_the_original_nothing() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    let first = given(&held, &held.ann, held.strategy, "bob").await;
    let again = given(&held, &bob, first, "bob").await;
    let beside = given(&held, &held.ann, held.strategy, "bob").await;
    let own = given(&held, &held.ann, held.strategy, "ann").await;
    let by = spent_as(&held, &bob, again, (FROM, TO)).await;
    for theirs in [first, beside] {
        let reply = lock_as(&held, &bob, theirs, (FROM, TO)).await;
        refused_by_own(&reply, "swept (copy)", (FROM, TO), &by);
    }
    let free = lock_as(&held, &held.ann, held.strategy, (FROM, TO)).await;
    assert_eq!(free.status, 201, "{}", free.text);
    spent_row(&held, own, (FROM, TO)).await;
    let reply = lock_as(
        &held,
        &held.ann,
        held.strategy,
        ("2026-10-01", "2026-10-30"),
    )
    .await;
    let details = reply.body["error"]["details"].as_array().unwrap();
    assert_eq!(details.len(), 1, "{}", reply.text);
    for hidden in ["bob".to_string(), again.to_string(), by.0, by.1.to_string()] {
        assert!(!reply.text.contains(&hidden), "{hidden}: {}", reply.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn a_copy_given_back_binds_its_first_original_and_not_the_user_it_came_through() {
    let held = held().await;
    let bob = held.app.user(&held.admin, "bob").await;
    let through = given(&held, &held.ann, held.strategy, "bob").await;
    let back = given(&held, &bob, through, "ann").await;
    let by = spent_as(&held, &held.ann, back, LATER).await;
    let original = lock_as(&held, &held.ann, held.strategy, LATER).await;
    refused_by_own(&original, "swept (copy)", LATER, &by);
    let theirs = lock_as(&held, &bob, through, LATER).await;
    assert_eq!(theirs.status, 201, "{}", theirs.text);
    spent_row(&held, through, (FROM, TO)).await;
    refused_by_dates_alone(&lock_as(&held, &held.ann, back, (FROM, TO)).await);
    let free = lock_as(&held, &held.ann, held.strategy, (FROM, TO)).await;
    assert_eq!(free.status, 201, "{}", free.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_copy_s_spend_reaches_its_original_past_a_deleted_copy_between_them() {
    let held = held().await;
    let ann = &held.ann;
    let between = given(&held, ann, held.strategy, "ann").await;
    let last = given(&held, ann, between, "ann").await;
    let path = format!("{STRATEGIES}/{between}");
    let deleted = held.app.call(Method::DELETE, &path, ann, None).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let by = spent_as(&held, ann, last, (FROM, TO)).await;
    let reply = lock_as(&held, ann, held.strategy, (FROM, TO)).await;
    refused_by_own(&reply, "swept (copy) (copy)", (FROM, TO), &by);
    held.app.stop().await;
}

#[tokio::test]
async fn an_original_s_lock_waits_for_its_copy_s_spend_not_yet_committed() {
    let held = held().await;
    let copied = given(&held, &held.ann, held.strategy, "ann").await;
    let pool = &held.app.pool;
    let mut connection = pool.acquire().await.unwrap();
    insert(&mut connection, copied, FROM, TO).await.unwrap();
    drop(connection);
    let mut spending = pool.begin().await.unwrap();
    sqlx::query(SPEND)
        .bind(copied)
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
    held.app.stop().await;
}
