use crate::db::sweeps::{SweepRow, TrialRow};
use crate::db::trials::{self, FamilyTrial};
use crate::jobs::builder::text;
use crate::jobs::runner::StopOnDrop;
use crate::jobs::sweep::{Sweeper, WALK_FORWARD};
use serde_json::Value;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::metrics::counted::TradeUnit;
use ssp_core::metrics::objective::{Direction, counts_trades, direction_of};
use ssp_core::results::json::write_json;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::view::{VIEW_DIR, ViewDay};
use ssp_core::sweep::ranking::score_of;
use ssp_core::validation::cscv::PAPER_GROUPS;
use ssp_core::validation::figures::{Scope, ScopeTrial, Series, figures, series_of};
use ssp_core::validation::report::{
    SHARPE_OF_PNL, VALIDATION_FILE, ValidationReport, cpcv_file, cscv_file,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

const STOPPED: &str = "the sweep stopped before its figures were written";

type Declared = Vec<(String, Vec<Value>)>;

struct PlannedTrial {
    trial_index: i32,
    daily: Option<String>,
    objective: Option<f64>,
    coordinates: Option<Vec<usize>>,
}

struct Planned {
    window: Option<i32>,
    trials: Vec<PlannedTrial>,
    others: Vec<String>,
    family_trials: usize,
}

struct Plan {
    stop: Arc<AtomicBool>,
    carries_positions: bool,
    objective: String,
    direction: Direction,
    groups: usize,
    steps: Vec<usize>,
    scopes: Vec<Planned>,
}

fn groups_of(sweep: &SweepRow) -> usize {
    let split = sweep.split.as_ref();
    let asked = split.and_then(|split| split.0["cpcv_groups"].as_u64());
    asked.map_or(PAPER_GROUPS, |groups| groups as usize)
}

fn declared_of(sweep: &SweepRow) -> Declared {
    let named = sweep.parameters.0.as_object().into_iter().flatten();
    let list = |values: &Value| values.as_array().cloned().unwrap_or_default();
    named
        .map(|(name, values)| (name.clone(), list(values)))
        .collect()
}

fn coordinates(declared: &Declared, row: &TrialRow) -> Option<Vec<usize>> {
    let chosen = row.parameters.as_ref()?.0.as_object()?;
    let place = |(name, values): &(String, Vec<Value>)| {
        let value = chosen.get(name)?;
        values.iter().position(|one| one == value)
    };
    declared.iter().map(place).collect()
}

fn scopes_of<'a>(sweep: &SweepRow, rows: &'a [TrialRow]) -> Vec<(Option<i32>, Vec<&'a TrialRow>)> {
    if sweep.kind != WALK_FORWARD {
        return vec![(None, rows.iter().collect())];
    }
    let mut windows: BTreeMap<i32, Vec<&TrialRow>> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.is_oos != Some(true)) {
        if let Some(window) = row.window_index {
            windows.entry(window).or_default().push(row);
        }
    }
    let scope = |(window, held)| (Some(window), held);
    windows.into_iter().map(scope).collect()
}

fn objective_of(row: &TrialRow, objective: &str, unit: TradeUnit) -> Option<f64> {
    let counted = !counts_trades(objective) || row.unit() == unit;
    score_of(&row.metrics.as_ref()?.0, objective).filter(|_| counted)
}

fn planned(
    window: Option<i32>,
    held: &[&TrialRow],
    family: &[FamilyTrial],
    objective: &str,
    declared: &Declared,
) -> Planned {
    let own: BTreeSet<Uuid> = held.iter().map(|row| row.id).collect();
    let is_own = |row: &&FamilyTrial| {
        let of_run = row.run_id.is_some_and(|run| own.contains(&run));
        of_run && row.adjustment_id.is_none()
    };
    let paths: BTreeMap<Uuid, &str> = family
        .iter()
        .filter(is_own)
        .filter_map(|row| Some((row.run_id?, row.daily_path.as_str())))
        .collect();
    let others = family.iter().filter(|row| !is_own(row));
    let unit = held.iter().map(|row| row.unit()).max().unwrap_or_default();
    let trial = |row: &&TrialRow| PlannedTrial {
        trial_index: row.trial_index,
        daily: paths.get(&row.id).map(|path| path.to_string()),
        objective: objective_of(row, objective, unit),
        coordinates: coordinates(declared, row),
    };
    Planned {
        window,
        trials: held.iter().map(trial).collect(),
        others: others.map(|row| row.daily_path.clone()).collect(),
        family_trials: family.first().map_or(0, |row| row.trials_total as usize),
    }
}

fn read_series(data: &Path, daily: &str) -> Series {
    match read_table::<ViewDay>(&data.join(daily)) {
        Ok(days) => series_of(&days),
        Err(error) => {
            tracing::warn!("sweep: the series {daily} is left out: {error}");
            None
        }
    }
}

fn scope_of(data: &Path, plan: &Plan, scope: Planned) -> Scope {
    let trial = |one: PlannedTrial| ScopeTrial {
        trial_index: one.trial_index,
        series: one.daily.and_then(|daily| read_series(data, &daily)),
        objective: one.objective,
        coordinates: one.coordinates,
    };
    Scope {
        window: scope.window,
        trials: scope.trials.into_iter().map(trial).collect(),
        others: scope
            .others
            .iter()
            .map(|daily| read_series(data, daily))
            .collect(),
        family_trials: scope.family_trials,
        direction: plan.direction,
        groups: plan.groups,
        steps: plan.steps.clone(),
        carries_positions: plan.carries_positions,
        stop: plan.stop.clone(),
    }
}

fn written(data: &Path, folder: &Path, mut plan: Plan) -> Result<(), String> {
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    std::fs::create_dir_all(&view).map_err(text)?;
    let mut scopes = Vec::with_capacity(plan.scopes.len());
    for scope in std::mem::take(&mut plan.scopes) {
        let scope = scope_of(data, &plan, scope);
        let found = figures(&scope);
        if plan.stop.load(Ordering::Relaxed) {
            return Err(STOPPED.to_string());
        }
        let file = view.join(cscv_file(scope.window));
        write_table(&file, &found.selections).map_err(text)?;
        let file = view.join(cpcv_file(scope.window));
        write_table(&file, &found.paths).map_err(text)?;
        scopes.push(found.figures);
    }
    let report = ValidationReport {
        sharpe_basis: SHARPE_OF_PNL,
        objective: plan.objective,
        scopes,
    };
    write_json(&view.join(VALIDATION_FILE), &report).map_err(text)?;
    write_json(&folder.join(VALIDATION_FILE), &report).map_err(text)
}

impl Sweeper {
    pub(crate) async fn validated(
        &self,
        sweep: &SweepRow,
        rows: &[TrialRow],
        folder: &Path,
        carries_positions: bool,
    ) -> Result<(), String> {
        let direction = direction_of(&sweep.objective).ok_or("the objective has no direction")?;
        let declared = declared_of(sweep);
        let pool = &self.builder.pool;
        let mut scopes = Vec::new();
        for (window, held) in scopes_of(sweep, rows) {
            let Some(first) = held.first() else {
                continue;
            };
            let family = trials::family_of(pool, first.id).await.map_err(text)?;
            scopes.push(planned(window, &held, &family, &sweep.objective, &declared));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_on_drop = StopOnDrop(stop.clone());
        let plan = Plan {
            stop,
            carries_positions,
            objective: sweep.objective.clone(),
            direction,
            groups: groups_of(sweep),
            steps: declared.iter().map(|(_, values)| values.len()).collect(),
            scopes,
        };
        let data: PathBuf = self.builder.app_data.clone();
        let folder = folder.to_path_buf();
        let work = move || written(&data, &folder, plan);
        tokio::task::spawn_blocking(work).await.map_err(text)?
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/sweep_validation.rs"]
mod tests;
