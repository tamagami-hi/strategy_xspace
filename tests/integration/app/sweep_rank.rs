use crate::limits::support::ready;
use crate::sweep_job::swept;
use crate::sweeps::SWEEPS;
use reqwest::Method;
use serde_json::json;
use sqlx::types::Json;
use uuid::Uuid;

#[tokio::test]
async fn a_never_traded_trial_is_the_best_at_a_sharpe_of_zero_in_the_read_and_the_list() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let pool = &work.app.pool;
    let trials: Vec<(Uuid, i32)> = sqlx::query_as(
        "select id, trial_index from runs where sweep_id = $1 and is_oos is not true \
         order by trial_index",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert!(trials.len() >= 2, "{trials:?}");
    sqlx::query("update sweeps set objective = 'sharpe' where id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    let traded = json!({ "sharpe": { "value": -0.5 }, "days_traded": { "value": 2 },
                         "net_pnl": { "value": -4000 } });
    let never = json!({ "sharpe": { "value": null }, "days_traded": { "value": 0 },
                        "net_pnl": { "value": 0 } });
    for (at, (trial, _)) in trials.iter().enumerate() {
        let metrics = if at == 1 { &never } else { &traded };
        sqlx::query("update runs set metrics = $2 where id = $1")
            .bind(trial)
            .bind(Json(metrics))
            .execute(pool)
            .await
            .unwrap();
    }
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    let listed = work.app.call(Method::GET, SWEEPS, &work.owner, None).await;
    let never_index = json!(trials[1].1);
    assert_eq!(
        read.body["best_trial"]["trial_index"], never_index,
        "{}",
        read.text
    );
    assert_eq!(
        listed.body["items"][0]["best_trial"]["trial_index"],
        never_index
    );
    ready.work.app.stop().await;
}
