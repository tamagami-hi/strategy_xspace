use crate::db::runs;
use crate::db::sweep_best;
use crate::db::sweeps::{self, SweepRow, TrialRow};
use crate::jobs::builder::{Tables, fields_of, text};
use crate::jobs::queue::JobRow;
use crate::jobs::sweep::{Pending, Sweeper, Wave};
use serde_json::Value;
use ssp_core::metrics::objective::{Direction, direction_of};
use ssp_core::spec::document::Document;
use ssp_core::spec::values::ParamValues;
use std::collections::BTreeSet;
use std::sync::Arc;
use uuid::Uuid;

pub const EMBARGO_SESSIONS: &str = "embargo_sessions";

fn embargo_in(split: Option<&Value>) -> Option<usize> {
    let sessions = split?.get(EMBARGO_SESSIONS)?.as_u64()?;
    usize::try_from(sessions).ok()
}

fn embargo_of(sweep: &SweepRow) -> Option<usize> {
    embargo_in(sweep.split.as_ref().map(|split| &split.0))
}

fn pick_of(row: &TrialRow, picks: &[ParamValues]) -> Option<ParamValues> {
    let at = row.trial_index as usize % (picks.len() + 1);
    picks.get(at).cloned()
}

fn pending_in(rows: &[&TrialRow], picks: &[ParamValues]) -> Vec<Pending> {
    let open = rows.iter().filter(|row| row.status != "done");
    open.filter_map(|row| {
        let values = pick_of(row, picks)?;
        Some(Pending { id: row.id, values })
    })
    .collect()
}

impl Sweeper {
    async fn window_wave(
        &self,
        job: &JobRow,
        id: Uuid,
        run: Uuid,
        document: &Arc<Document>,
        tables: &Arc<Tables>,
        wave: Wave,
    ) -> Result<(), String> {
        if wave.pending.is_empty() {
            return Ok(());
        }
        let pool = &self.builder.pool;
        let sweep = sweeps::by_id(pool, id).await.map_err(text)?;
        let sweep: SweepRow = sweep.ok_or("the sweep is gone")?;
        let row = runs::by_id(pool, run).await.map_err(text)?;
        let fields = fields_of(&row.ok_or("the trial is gone")?)?;
        self.wave(job, &sweep, document, tables, fields, wave).await
    }

    async fn frozen(
        &self,
        sweep: &SweepRow,
        window: i32,
        rows: &[&TrialRow],
        picks: &[ParamValues],
    ) -> Result<ParamValues, String> {
        let pool = &self.builder.pool;
        let maximise = direction_of(&sweep.objective) != Some(Direction::Minimise);
        let objective = &sweep.objective;
        let best = sweep_best::best_in_window(pool, sweep.id, window, objective, maximise)
            .await
            .map_err(text)?;
        let best = best.ok_or(format!(
            "no trial of window {window} has a value for {objective}"
        ))?;
        let chosen = rows.iter().find(|row| row.id == best);
        let chosen = chosen.and_then(|row| pick_of(row, picks));
        chosen.ok_or("the window's best trial has no parameters".to_string())
    }

    pub(crate) async fn walk(
        &self,
        job: &JobRow,
        sweep: &SweepRow,
        document: &Arc<Document>,
        tables: &Arc<Tables>,
        picks: &[ParamValues],
    ) -> Result<(), String> {
        let pool = &self.builder.pool;
        let rows = sweeps::trials(pool, sweep.id).await.map_err(text)?;
        let windows: BTreeSet<i32> = rows.iter().filter_map(|row| row.window_index).collect();
        for window in windows {
            let held: Vec<&TrialRow> = rows
                .iter()
                .filter(|row| row.window_index == Some(window))
                .collect();
            let (tested, trained): (Vec<&TrialRow>, Vec<&TrialRow>) =
                held.into_iter().partition(|row| row.is_oos == Some(true));
            let first = trained.first().ok_or("a window has no in-sample trial")?;
            let in_sample = Wave {
                pending: pending_in(&trained, picks),
                embargo: embargo_of(sweep),
            };
            self.window_wave(job, sweep.id, first.id, document, tables, in_sample)
                .await?;
            let test = tested
                .first()
                .ok_or("a window has no out-of-sample trial")?;
            if test.status == "done" {
                continue;
            }
            let values = self.frozen(sweep, window, &trained, picks).await?;
            let chosen: Value = serde_json::to_value(&values).map_err(text)?;
            sweeps::set_parameters(pool, test.id, &chosen)
                .await
                .map_err(text)?;
            let out_of_sample = Wave {
                pending: vec![Pending {
                    id: test.id,
                    values,
                }],
                embargo: embargo_of(sweep),
            };
            self.window_wave(job, sweep.id, test.id, document, tables, out_of_sample)
                .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/walk_forward.rs"]
mod tests;
