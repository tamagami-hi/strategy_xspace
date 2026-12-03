use crate::db::sweeps::TrialRow;
use sqlx::{FromRow, PgPool};
use ssp_core::metrics::objective::counts_trades;
use uuid::Uuid;

#[derive(FromRow)]
struct BestRow {
    sweep_id: Uuid,
    #[sqlx(flatten)]
    trial: TrialRow,
}

pub async fn best_trial(
    pool: &PgPool,
    sweep: Uuid,
    objective: &str,
    maximise: bool,
) -> sqlx::Result<Option<TrialRow>> {
    sqlx::query_as(
        "select id, trial_index, parameters, metrics, is_oos, window_index, status from runs \
         where sweep_id = $1 and status = 'done' and is_oos is not true \
         and metrics->$2->>'value' is not null order by \
         case when $4 then coalesce(metrics->>'trades_counted', 'legs') = 'positions' end desc, \
         case when $3 then (metrics->$2->>'value')::numeric end desc, \
         case when not $3 then (metrics->$2->>'value')::numeric end asc, trial_index limit 1",
    )
    .bind(sweep)
    .bind(objective)
    .bind(maximise)
    .bind(counts_trades(objective))
    .fetch_optional(pool)
    .await
}

pub async fn best_trials(
    pool: &PgPool,
    sweeps: &[(Uuid, String, bool)],
) -> sqlx::Result<Vec<(Uuid, TrialRow)>> {
    let ids: Vec<Uuid> = sweeps.iter().map(|(id, _, _)| *id).collect();
    let keys: Vec<&str> = sweeps.iter().map(|(_, key, _)| key.as_str()).collect();
    let most: Vec<bool> = sweeps.iter().map(|(_, _, most)| *most).collect();
    let counts: Vec<bool> = keys.iter().map(|key| counts_trades(key)).collect();
    let rows: Vec<BestRow> = sqlx::query_as(
        "select w.id as sweep_id, b.id, b.trial_index, b.parameters, b.metrics, b.is_oos, \
         b.window_index, b.status from unnest($1::uuid[], $2::text[], $3::bool[], $4::bool[]) \
         as w (id, objective, maximise, counts) cross join lateral (select r.* from runs r \
         where r.sweep_id = w.id and r.status = 'done' and r.is_oos is not true \
         and r.metrics->w.objective->>'value' is not null order by \
         case when w.counts then coalesce(r.metrics->>'trades_counted', 'legs') = 'positions' \
         end desc, \
         case when w.maximise then (r.metrics->w.objective->>'value')::numeric end desc, \
         case when not w.maximise then (r.metrics->w.objective->>'value')::numeric end asc, \
         r.trial_index limit 1) b",
    )
    .bind(&ids)
    .bind(&keys)
    .bind(&most)
    .bind(&counts)
    .fetch_all(pool)
    .await?;
    let split = |row: BestRow| (row.sweep_id, row.trial);
    Ok(rows.into_iter().map(split).collect())
}

pub async fn best_in_window(
    pool: &PgPool,
    sweep: Uuid,
    window: i32,
    objective: &str,
    maximise: bool,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "select id from runs where sweep_id = $1 and window_index = $2 and status = 'done' \
         and is_oos is not true and metrics->$3->>'value' is not null order by \
         case when $5 then coalesce(metrics->>'trades_counted', 'legs') = 'positions' end desc, \
         case when $4 then (metrics->$3->>'value')::numeric end desc, \
         case when not $4 then (metrics->$3->>'value')::numeric end asc, trial_index limit 1",
    )
    .bind(sweep)
    .bind(window)
    .bind(objective)
    .bind(maximise)
    .bind(counts_trades(objective))
    .fetch_optional(pool)
    .await
}
