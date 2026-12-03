use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::sweeps::{self, TrialRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::filters;
use crate::http::results::checked;
use crate::http::sweeps::{best_of, readable, trial_view};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::metrics::counted::TradeUnit;
use ssp_core::metrics::objective::{OBJECTIVES, counts_trades};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use uuid::Uuid;

const TRIAL_INDEX: &str = "trial_index";

#[derive(Debug, Default, Deserialize)]
pub struct TrialsQuery {
    pub sort: Option<String>,
    pub order: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SurfaceQuery {
    pub x: String,
    pub y: String,
    pub metric: String,
}

fn known_metric(name: &str) -> bool {
    OBJECTIVES.iter().any(|(key, _)| *key == name)
}

fn metric_of(row: &TrialRow, metric: &str) -> Option<f64> {
    let metrics = row.metrics.as_ref()?;
    metrics.0[metric]["value"].as_f64()
}

fn by_metric(one: &TrialRow, other: &TrialRow, metric: &str, descending: bool) -> Ordering {
    match (metric_of(one, metric), metric_of(other, metric)) {
        (Some(one), Some(other)) if descending => other.total_cmp(&one),
        (Some(one), Some(other)) => one.total_cmp(&other),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn by_unit(one: &TrialRow, other: &TrialRow, metric: &str) -> Ordering {
    let positions_first = |row: &TrialRow| row.unit() != TradeUnit::Positions;
    match counts_trades(metric) {
        true => positions_first(one).cmp(&positions_first(other)),
        false => Ordering::Equal,
    }
}

fn sorted(mut rows: Vec<TrialRow>, sort: &str, descending: bool) -> Vec<TrialRow> {
    rows.sort_by(|one, other| {
        let by_index = one.trial_index.cmp(&other.trial_index);
        let index = if descending {
            by_index.reverse()
        } else {
            by_index
        };
        match sort {
            TRIAL_INDEX => index,
            metric => by_unit(one, other, metric)
                .then(by_metric(one, other, metric, descending))
                .then(by_index),
        }
    });
    rows
}

pub async fn trials(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<TrialsQuery>,
) -> Result<Json<Value>, ApiError> {
    let row = readable(&state, &signed, id).await?;
    let mut problems = Vec::new();
    let sort = query.sort.as_deref().unwrap_or(TRIAL_INDEX);
    if sort != TRIAL_INDEX && !known_metric(sort) {
        problems.push(detail(
            "sort",
            "trial_index or a metric a sweep may optimise",
        ));
    }
    let descending = match query.order.as_deref() {
        None | Some("asc") => false,
        Some("desc") => true,
        Some(_) => {
            problems.push(detail("order", "asc or desc"));
            false
        }
    };
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let rows = sweeps::trials(state.pool()?, row.id).await?;
    let rows = sorted(rows, sort, descending);
    let total = rows.len();
    let units: BTreeSet<TradeUnit> = rows.iter().map(TrialRow::unit).collect();
    let (kept, next_cursor) = paged.take(rows);
    let items: Vec<Value> = kept.iter().map(trial_view).collect();
    Ok(Json(json!({
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
        "trades_counted": units,
    })))
}

fn values_of(parameters: &Value, name: &str) -> Option<Vec<Value>> {
    parameters[name].as_array().cloned()
}

fn chosen(row: &TrialRow) -> Option<&Map<String, Value>> {
    row.parameters.as_ref()?.0.as_object()
}

fn holds(row: &TrialRow, fixed: &Map<String, Value>) -> bool {
    let Some(values) = chosen(row) else {
        return false;
    };
    fixed
        .iter()
        .all(|(name, value)| values.get(name) == Some(value))
}

fn cell(rows: &[TrialRow], axes: [(&str, &Value); 2], metric: &str) -> Option<f64> {
    let at = |row: &&TrialRow| {
        let values = chosen(row);
        let on = |(name, value): &(&str, &Value)| {
            values.is_some_and(|values| values.get(*name) == Some(*value))
        };
        axes.iter().all(on)
    };
    rows.iter().find(at).and_then(|row| metric_of(row, metric))
}

pub async fn surface(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<SurfaceQuery>,
) -> Result<Json<Value>, ApiError> {
    let row = readable(&state, &signed, id).await?;
    let mut problems = Vec::new();
    let parameters = &row.parameters.0;
    let (xs, ys) = (
        values_of(parameters, &query.x),
        values_of(parameters, &query.y),
    );
    if xs.is_none() {
        problems.push(detail("x", "a parameter the sweep varied"));
    }
    if ys.is_none() || query.x == query.y {
        problems.push(detail("y", "another parameter the sweep varied"));
    }
    if !known_metric(&query.metric) {
        problems.push(detail("metric", "a metric a sweep may optimise"));
    }
    checked(problems)?;
    let (xs, ys) = (xs.unwrap_or_default(), ys.unwrap_or_default());
    let best = best_of(&state, &row).await?;
    let mut fixed = Map::new();
    if let Some(values) = best.as_ref().and_then(chosen) {
        let others = values
            .iter()
            .filter(|(name, _)| **name != query.x && **name != query.y);
        fixed.extend(others.map(|(name, value)| (name.clone(), value.clone())));
    }
    let rows = sweeps::trials(state.pool()?, row.id).await?;
    let done = rows.iter().filter(|trial| trial.status == "done");
    let kept: Vec<TrialRow> = done.filter(|trial| holds(trial, &fixed)).cloned().collect();
    let line = |y: &Value| -> Vec<Option<f64>> {
        let at = |x: &Value| cell(&kept, [(&query.x, x), (&query.y, y)], &query.metric);
        xs.iter().map(at).collect()
    };
    let z: Vec<Vec<Option<f64>>> = ys.iter().map(line).collect();
    let unit = kept.iter().find_map(|trial| {
        let metrics = trial.metrics.as_ref()?;
        metrics.0[&query.metric]["unit"]
            .as_str()
            .map(str::to_string)
    });
    Ok(Json(json!({
        "x": { "name": query.x, "values": xs },
        "y": { "name": query.y, "values": ys },
        "metric": query.metric,
        "unit": unit,
        "z": z,
        "fixed": fixed,
    })))
}
