use crate::db::sweeps::TrialRow;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use ssp_core::sweep::ranking::{Candidate, ranked};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(FromRow)]
struct Scored {
    sweep_id: Uuid,
    id: Uuid,
    trial_index: i32,
    scored: Json<Value>,
}

pub fn chosen<'a, T>(
    objective: &str,
    trials: &'a [T],
    scored: impl Fn(&T) -> (i32, Option<&Value>),
) -> Option<&'a T> {
    let candidates: Vec<Candidate> = trials
        .iter()
        .map(|trial| {
            let (index, metrics) = scored(trial);
            Candidate::of(i64::from(index), metrics, objective)
        })
        .collect();
    ranked(objective, &candidates)
        .first()
        .map(|place| &trials[*place])
}

pub fn best_of<'a>(objective: &str, rows: &[&'a TrialRow]) -> Option<&'a TrialRow> {
    let done: Vec<&TrialRow> = rows
        .iter()
        .copied()
        .filter(|row| row.status == "done" && row.is_oos != Some(true))
        .collect();
    let found = chosen(objective, &done, |row| {
        (
            row.trial_index,
            row.metrics.as_ref().map(|metrics| &metrics.0),
        )
    });
    found.copied()
}

async fn scored(pool: &PgPool, sweeps: &[(Uuid, String)]) -> sqlx::Result<Vec<Scored>> {
    let ids: Vec<Uuid> = sweeps.iter().map(|(id, _)| *id).collect();
    let keys: Vec<&str> = sweeps.iter().map(|(_, key)| key.as_str()).collect();
    sqlx::query_as(
        "select r.sweep_id, r.id, r.trial_index, jsonb_build_object(w.objective, \
         r.metrics->w.objective, 'days_traded', r.metrics->'days_traded', 'net_pnl', \
         r.metrics->'net_pnl', 'trades_counted', r.metrics->'trades_counted') as scored \
         from unnest($1::uuid[], $2::text[]) as w (id, objective) join runs r \
         on r.sweep_id = w.id where r.status = 'done' and r.is_oos is not true \
         order by r.sweep_id, r.trial_index",
    )
    .bind(&ids)
    .bind(&keys)
    .fetch_all(pool)
    .await
}

pub async fn best_trials(
    pool: &PgPool,
    sweeps: &[(Uuid, String)],
) -> sqlx::Result<Vec<(Uuid, TrialRow)>> {
    let mut by_sweep: BTreeMap<Uuid, Vec<Scored>> = BTreeMap::new();
    for row in scored(pool, sweeps).await? {
        by_sweep.entry(row.sweep_id).or_default().push(row);
    }
    let best: Vec<(Uuid, Uuid)> = sweeps
        .iter()
        .filter_map(|(sweep, objective)| {
            let held = by_sweep.get(sweep)?;
            let found = chosen(objective, held, |row| {
                (row.trial_index, Some(&row.scored.0))
            })?;
            Some((*sweep, found.id))
        })
        .collect();
    let ids: Vec<Uuid> = best.iter().map(|(_, id)| *id).collect();
    let rows: Vec<TrialRow> = sqlx::query_as(
        "select id, trial_index, parameters, metrics, is_oos, window_index, status from runs \
         where id = any($1)",
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    let mut rows: BTreeMap<Uuid, TrialRow> = rows.into_iter().map(|row| (row.id, row)).collect();
    let paired = best
        .into_iter()
        .filter_map(|(sweep, id)| Some((sweep, rows.remove(&id)?)));
    Ok(paired.collect())
}

pub async fn best_trial(
    pool: &PgPool,
    sweep: Uuid,
    objective: &str,
) -> sqlx::Result<Option<TrialRow>> {
    let found = best_trials(pool, &[(sweep, objective.to_string())]).await?;
    Ok(found.into_iter().next().map(|(_, row)| row))
}
