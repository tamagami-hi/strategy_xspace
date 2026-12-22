use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::runs;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::http::results::{metrics_of, opened};
use crate::http::run_files::RunFiles;
use crate::http::unknowns::unknowns_of;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::results::daily::DayStatus;
use ssp_core::results::view::ViewDay;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;
use uuid::Uuid;

const MOST_RUNS: usize = 6;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompareBody {
    pub run_ids: Vec<Uuid>,
    #[serde(default)]
    pub adjustments: BTreeMap<Uuid, Uuid>,
}

type Series = BTreeMap<Date, Option<i64>>;

fn series_of(days: &[ViewDay]) -> Series {
    days.iter()
        .map(|day| (day.day.date, day.day.net_pnl.filter(|_| day.kept)))
        .collect()
}

fn held_of(days: &[ViewDay]) -> BTreeSet<Date> {
    let held = [DayStatus::Traded, DayStatus::NoTrade, DayStatus::Filtered];
    days.iter()
        .filter(|day| held.contains(&day.day.status))
        .map(|day| day.day.date)
        .collect()
}

fn only_in(ids: &[Uuid], held: &[BTreeSet<Date>]) -> BTreeMap<String, Vec<String>> {
    let alone = |at: usize| {
        let others = |date: &&Date| {
            !held
                .iter()
                .enumerate()
                .any(|(other, days)| other != at && days.contains(date))
        };
        held[at]
            .iter()
            .filter(others)
            .map(Date::to_string)
            .collect()
    };
    ids.iter()
        .enumerate()
        .map(|(at, id)| (id.to_string(), alone(at)))
        .collect()
}

fn filtered_of(days: &[ViewDay]) -> Vec<String> {
    days.iter()
        .filter(|day| !day.kept && day.day.status == DayStatus::Filtered)
        .map(|day| day.day.date.to_string())
        .collect()
}

pub fn pearson(pairs: &[(f64, f64)]) -> Option<f64> {
    let n = pairs.len() as f64;
    if pairs.len() < 2 {
        return None;
    }
    let (mean_a, mean_b) = (
        pairs.iter().map(|pair| pair.0).sum::<f64>() / n,
        pairs.iter().map(|pair| pair.1).sum::<f64>() / n,
    );
    let (mut both, mut only_a, mut only_b) = (0.0, 0.0, 0.0);
    for (a, b) in pairs {
        both += (a - mean_a) * (b - mean_b);
        only_a += (a - mean_a).powi(2);
        only_b += (b - mean_b).powi(2);
    }
    let scale = (only_a * only_b).sqrt();
    (scale > 0.0).then(|| both / scale)
}

fn correlations(ids: &[Uuid], series: &[Series]) -> Vec<Value> {
    let mut pairs = Vec::new();
    for (first, a) in series.iter().enumerate() {
        for (second, b) in series.iter().enumerate().skip(first + 1) {
            let shared: Vec<(f64, f64)> = a
                .iter()
                .filter_map(|(date, value)| {
                    let (left, right) = ((*value)?, (*b.get(date)?)?);
                    Some((left as f64, right as f64))
                })
                .collect();
            pairs.push(json!({
                "run_a": ids[first],
                "run_b": ids[second],
                "value": pearson(&shared),
                "n": shared.len(),
            }));
        }
    }
    pairs
}

pub async fn compare(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<CompareBody>,
) -> Result<Json<Value>, ApiError> {
    if body.run_ids.is_empty() || body.run_ids.len() > MOST_RUNS {
        let problem = detail("run_ids", "one to six runs");
        return Err(ApiError::validation(
            "the comparison is refused",
            vec![problem],
        ));
    }
    let (mut listed, mut series, mut held) = (Vec::new(), Vec::new(), Vec::new());
    let mut filtered = BTreeMap::new();
    for id in &body.run_ids {
        let asked = body.adjustments.get(id).map(Uuid::to_string);
        let opened = opened(&state, &signed, *id, asked.as_deref()).await?;
        let run = runs::by_id(state.pool()?, *id).await?;
        let run = run.ok_or_else(ApiError::not_found)?;
        let files = RunFiles::new(&opened);
        let metrics = metrics_of(&state, &files).await?;
        let unknown = unknowns_of(&state, &files, &metrics).await?;
        let days = files.view_days()?;
        series.push(series_of(days));
        held.push(held_of(days));
        filtered.insert(id.to_string(), filtered_of(days));
        listed.push(json!({
            "run_id": id,
            "name": run.name,
            "view": opened.name(),
            "metrics": metrics,
            "unknown": unknown,
        }));
    }
    let dates: BTreeSet<Date> = series.iter().flat_map(|one| one.keys().copied()).collect();
    let daily: BTreeMap<String, Vec<Option<i64>>> = body
        .run_ids
        .iter()
        .zip(&series)
        .map(|(id, one)| {
            let aligned = dates.iter().map(|date| one.get(date).copied().flatten());
            (id.to_string(), aligned.collect())
        })
        .collect();
    let dates: Vec<String> = dates.iter().map(Date::to_string).collect();
    Ok(Json(json!({
        "runs": listed,
        "dates": dates,
        "daily": daily,
        "filtered": filtered,
        "only_in": only_in(&body.run_ids, &held),
        "correlations": correlations(&body.run_ids, &series),
    })))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/compare.rs"]
mod tests;
