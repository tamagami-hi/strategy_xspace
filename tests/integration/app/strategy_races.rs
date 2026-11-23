use crate::commit_races::{AT_COMMIT, AT_THE_GATE, BEHIND_A_ROW, gate_on, until, watcher};
use crate::limits::support::{Work, queued};
use crate::runs::{post_run, run_body};
use crate::strategy_delete::{number, removed};
use uuid::Uuid;

const STRATEGY: &str = "select count(*) from strategies where id = $1";
const RUNS_OF: &str = "select count(*) from runs where strategy_id = $1";

async fn stands(work: &Work) -> (i64, i64) {
    let strategy = number(work, STRATEGY, work.strategy).await;
    (strategy, number(work, RUNS_OF, work.strategy).await)
}

#[tokio::test]
async fn a_strategy_deleted_as_a_run_of_it_is_asked_for_stays_with_the_run() {
    let work = queued().await;
    let pool = watcher(&work.app).await;
    let mut asking = pool.begin().await.unwrap();
    sqlx::query("select 1 from strategies where id = $1 for share")
        .bind(work.strategy)
        .execute(&mut *asking)
        .await
        .unwrap();
    let (reply, ()) = tokio::join!(removed(&work, work.strategy, ""), async {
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
    assert_eq!(stands(&work).await, (1, 1));
    work.app.stop().await;
}

#[tokio::test]
async fn a_run_asked_for_as_its_strategy_is_deleted_is_refused_as_not_found() {
    let work = queued().await;
    let pool = watcher(&work.app).await;
    let gate = gate_on(&pool, "delete on strategies", AT_COMMIT).await;
    let body = run_body(work.strategy, "2026-09-01", "2026-10-29");
    let (reply, asked, ()) = tokio::join!(
        removed(&work, work.strategy, ""),
        async {
            until(&pool, AT_THE_GATE).await;
            post_run(&work.app, &work.owner, body).await
        },
        async {
            until(&pool, BEHIND_A_ROW).await;
            gate.commit().await.unwrap();
        }
    );
    assert_eq!(reply.status, 204, "{}", reply.text);
    assert_eq!(asked.status, 404, "{}", asked.text);
    assert_eq!(stands(&work).await, (0, 0));
    work.app.stop().await;
}
