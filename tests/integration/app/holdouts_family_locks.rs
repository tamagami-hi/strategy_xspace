use crate::holdouts::{FROM, TO};
use crate::holdouts_copied_dates as family;
use crate::holdouts_copied_locks::{call, done, every_run, given, lock, locked, refused, spend};
use crate::holdouts_spent_dates::lock_as;
use crate::limits::support::{Work, ready};
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy::{create, edited};
use crate::sweeps::{Held, held};
use uuid::Uuid;

const BY_ITS_COPY: &str = "the hold-out from 2026-10-27 to 2026-10-28 of your strategy \
     \"straddle (copy)\", of the same family of copies, is locked";
const BY_THE_ORIGINAL: &str = "the hold-out from 2026-10-27 to 2026-10-28 of your strategy \
     \"straddle\", of the same family of copies, is locked";

async fn going(work: &Work, strategy: Uuid) -> Uuid {
    let run = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, \
         date_to, data_mode, fill_model, status) select $1, owner_id, id, 1, 'going', \
         '2026-10-26', '2026-10-27', 'per_second', 'next_touch', 'running' \
         from strategies where id = $2",
    )
    .bind(run)
    .bind(strategy)
    .execute(&work.app.pool)
    .await
    .unwrap();
    run
}

async fn ended(work: &Work, run: Uuid) {
    sqlx::query("update runs set status = 'done', finished_at = now() where id = $1")
        .bind(run)
        .execute(&work.app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_copy_s_lock_stops_every_way_to_run_its_original_and_its_other_copies() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let holding = given(work, ann, work.strategy, "ann").await;
    let other = given(work, ann, work.strategy, "ann").await;
    let below_the_other = given(work, ann, other, "ann").await;
    locked(work, ann, holding).await;
    for strategy in [work.strategy, other, below_the_other] {
        for (path, body) in every_run(strategy) {
            refused(&call(work, ann, &path, body).await, BY_ITS_COPY, &path);
        }
    }
    let beside = run_body(work.strategy, "2026-10-26", "2026-10-26");
    let clear = post_run(&work.app, ann, beside).await;
    assert_eq!(clear.status, 202, "{}", clear.text);
    done(ready).await;
}

#[tokio::test]
async fn another_user_s_lock_holds_their_own_family_and_nobody_else() {
    let ready = ready().await;
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    let own = given(work, &work.owner, work.strategy, "ann").await;
    let theirs = given(work, &work.owner, work.strategy, "bob").await;
    let again = given(work, &bob, theirs, "bob").await;
    let beside = given(work, &work.owner, work.strategy, "bob").await;
    locked(work, &bob, again).await;
    let over = |strategy| run_body(strategy, "2026-10-26", FROM);
    for strategy in [theirs, beside] {
        let held = call(work, &bob, RUNS, over(strategy)).await;
        refused(&held, BY_ITS_COPY, "bob's own family");
    }
    for strategy in [work.strategy, own] {
        let free = call(work, &work.owner, RUNS, over(strategy)).await;
        assert_eq!(free.status, 202, "{}", free.text);
    }
    done(ready).await;
}

#[tokio::test]
async fn hold_outs_over_the_same_dates_are_spent_in_the_order_they_were_locked() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let copied = given(work, ann, work.strategy, "ann").await;
    let other = given(work, ann, work.strategy, "ann").await;
    let first = locked(work, ann, copied).await;
    let second = locked(work, ann, work.strategy).await;
    let third = locked(work, ann, other).await;
    for later in [&second, &third] {
        let early = spend(work, ann, later).await;
        refused(&early, BY_ITS_COPY, "before the first is spent");
    }
    assert_eq!(spend(work, ann, &first).await.status, 202);
    let early = spend(work, ann, &third).await;
    refused(&early, BY_THE_ORIGINAL, "before the second is spent");
    for next in [&second, &third] {
        let reply = spend(work, ann, next).await;
        assert_eq!(reply.status, 202, "{}", reply.text);
    }
    done(ready).await;
}

#[tokio::test]
async fn a_lock_waits_for_the_work_of_the_user_s_whole_family_and_never_for_another_s() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let bob = work.app.user(&work.admin, "bob").await;
    let theirs = given(work, ann, work.strategy, "bob").await;
    let copied = given(work, ann, work.strategy, "ann").await;
    let other = given(work, ann, work.strategy, "ann").await;
    let below = given(work, ann, copied, "ann").await;
    going(work, theirs).await;
    let named = [
        (work.strategy, "straddle"),
        (other, "straddle (copy 2)"),
        (below, "straddle (copy) (copy)"),
    ];
    for (strategy, name) in named {
        let run = going(work, strategy).await;
        let reply = lock(work, ann, copied, FROM, TO).await;
        assert_eq!(reply.status, 409, "{name}: {}", reply.text);
        let message = format!(
            "a run or sweep of your strategy \"{name}\", of the same family of copies, over \
             these dates has not ended"
        );
        assert_eq!(reply.body["error"]["message"], message);
        ended(work, run).await;
    }
    locked(work, ann, copied).await;
    going(work, work.strategy).await;
    sqlx::query("update runs set status = 'done' where strategy_id = $1")
        .bind(theirs)
        .execute(&work.app.pool)
        .await
        .unwrap();
    locked(work, &bob, theirs).await;
    done(ready).await;
}

#[tokio::test]
async fn a_removed_copy_s_lock_holds_its_family_no_more() {
    let ready = ready().await;
    let work = &ready.work;
    let ann = &work.owner;
    let copied = given(work, ann, work.strategy, "ann").await;
    locked(work, ann, copied).await;
    let over = || run_body(work.strategy, "2026-10-26", FROM);
    refused(
        &call(work, ann, RUNS, over()).await,
        BY_ITS_COPY,
        "before the removal",
    );
    sqlx::query("update strategies set removed_at = now(), archived = true where id = $1")
        .bind(copied)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let free = call(work, ann, RUNS, over()).await;
    assert_eq!(free.status, 202, "{}", free.text);
    done(ready).await;
}

async fn raced(held: &Held, round: usize) -> (Uuid, Uuid) {
    let name = format!("raced {round}");
    let made = create(&held.app, &held.ann, &name, edited(|_| {})).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let source: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let copied = family::given(held, &held.ann, source, "ann").await;
    match round % 2 {
        0 => (source, copied),
        _ => (copied, source),
    }
}

#[tokio::test]
async fn a_run_and_a_lock_of_one_family_at_the_same_moment_never_both_pass() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    for round in 0..8 {
        let (running, locking) = raced(&held, round).await;
        let (run, lock) = tokio::join!(
            post_run(app, ann, run_body(running, "2026-10-26", FROM)),
            lock_as(&held, ann, locking, (FROM, TO))
        );
        let both = run.status == 202 && lock.status == 201;
        assert!(!both, "round {round}: {} {}", run.text, lock.text);
        assert!(run.status == 202 || lock.status == 201, "round {round}");
    }
    held.app.stop().await;
}
