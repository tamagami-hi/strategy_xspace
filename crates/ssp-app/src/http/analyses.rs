use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::analysis_rows::{self, AnalysisRow, NewAnalysis};
use crate::db::caller::{self, Caller};
use crate::db::runs;
use crate::http::AppState;
use crate::http::arrow::{Format, format_of, stream_reply};
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::limits::admission::admit;
use crate::http::results::checked;
use crate::jobs::analysis::seed as derived_seed;
use crate::jobs::builder::run_folder;
use crate::jobs::hold;
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::results::json::read_json;
use ssp_core::results::plain::{plain_batches, plain_rows};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

const KINDS: [&str; 4] = ["full", "validation", "monte_carlo", "regimes"];
const UNFINISHED: [&str; 3] = ["queued", "claimed", "running"];
const REPORT: &str = "report.json";
const MANIFEST: &str = "manifest.json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisBody {
    subject_kind: String,
    subject_ids: Vec<Uuid>,
    adjustment_id: Option<Uuid>,
    kind: String,
    #[serde(default)]
    parameters: Option<Value>,
    seed: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TableQuery {
    format: Option<String>,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the analysis is refused", vec![detail(path, problem)])
}

fn data_of(state: &AppState) -> Result<&PathBuf, ApiError> {
    state
        .app_data
        .as_ref()
        .ok_or_else(|| ApiError::unconfigured("SSP_APP_DATA_DIR is unset, so no results are kept"))
}

async fn starts_after(state: &AppState, now: OffsetDateTime) -> Result<Option<i64>, ApiError> {
    let hold = hold::current(state.pool()?, now)
        .await
        .map_err(ApiError::internal)?;
    Ok(hold.held_until.filter(|_| hold.holds_work()).map(unix_ms))
}

async fn readable(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<AnalysisRow, ApiError> {
    let pool = state.pool()?;
    let row = analysis_rows::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let caller = Caller::of(signed);
    if row.owner_id == caller.id {
        return Ok(row);
    }
    let subject = row
        .subject_ids
        .first()
        .filter(|_| row.subject_kind == "run");
    let Some(run) = subject else {
        return Err(ApiError::not_found());
    };
    caller::run(pool, &caller, *run, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(row)
}

fn own_report(folder: &Path, id: Uuid) -> Option<Value> {
    let manifest: Value = read_json(&folder.join(MANIFEST)).ok()?;
    let written = manifest["analysis_id"].as_str()? == id.to_string();
    written.then(|| read_json(&folder.join(REPORT)).ok())?
}

fn no_outputs(row: &AnalysisRow) -> ApiError {
    match UNFINISHED.contains(&row.status.as_str()) {
        true => ApiError::conflict(format!("the analysis is {}", row.status)),
        false => ApiError::not_found(),
    }
}

struct Outputs {
    folder: PathBuf,
    report: Value,
}

async fn outputs(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<Outputs, ApiError> {
    let row = readable(state, signed, id).await?;
    let folder = data_of(state)?.join(&row.output_path);
    let report = own_report(&folder, id).ok_or_else(|| no_outputs(&row))?;
    Ok(Outputs { folder, report })
}

impl Outputs {
    fn lists(&self, key: &str, name: &str) -> Result<(), ApiError> {
        let names = self.report[key].as_array();
        names
            .filter(|names| names.iter().any(|listed| listed == name))
            .map(|_| ())
            .ok_or_else(ApiError::not_found)
    }
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = readable(&state, &signed, id).await?;
    let report = own_report(&data_of(&state)?.join(&row.output_path), id);
    let listed = |key: &str| {
        report
            .as_ref()
            .map_or(json!([]), |found| found[key].clone())
    };
    let waiting = row.status == "queued";
    let starts = match waiting {
        true => starts_after(&state, state.clock.now()).await?,
        false => None,
    };
    Ok(Json(json!({
        "id": row.id,
        "status": row.status,
        "kind": row.kind,
        "subject_kind": row.subject_kind,
        "subject_ids": row.subject_ids,
        "adjustment_id": row.adjustment_id,
        "parameters": row.parameters.0,
        "seed": row.seed,
        "starts_after_ts": starts,
        "summary": row.summary.map(|summary| summary.0),
        "figures": listed("figures"),
        "tables": listed("tables"),
    })))
}

pub async fn report(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let outputs = outputs(&state, &signed, id).await?;
    Ok(Json(outputs.report))
}

pub async fn figure(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, name)): Ids<(Uuid, String)>,
) -> Result<Json<Value>, ApiError> {
    let outputs = outputs(&state, &signed, id).await?;
    outputs.lists("figures", &name)?;
    let path = outputs.folder.join("figures").join(format!("{name}.json"));
    let figure = read_json(&path).map_err(ApiError::internal)?;
    Ok(Json(figure))
}

pub async fn table(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, name)): Ids<(Uuid, String)>,
    Params(query): Params<TableQuery>,
) -> Result<Response, ApiError> {
    let mut problems = Vec::new();
    let format = format_of(query.format.as_deref(), &mut problems);
    checked(problems)?;
    let outputs = outputs(&state, &signed, id).await?;
    outputs.lists("tables", &name)?;
    let path = outputs
        .folder
        .join("tables")
        .join(format!("{name}.parquet"));
    if format == Format::Arrow {
        let (schema, batches) = tokio::task::spawn_blocking(move || plain_batches(&path))
            .await
            .map_err(ApiError::internal)?
            .map_err(ApiError::internal)?;
        return stream_reply(&schema, &batches);
    }
    let rows = tokio::task::spawn_blocking(move || plain_rows(&path))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "name": name, "rows": rows })).into_response())
}

fn seed_of(body: &AnalysisBody, run: Uuid) -> Result<String, ApiError> {
    let derived = || derived_seed(run, body.adjustment_id, &body.kind).to_string();
    match &body.seed {
        None => Ok(derived()),
        Some(text) => match text.parse::<u64>() {
            Ok(seed) => Ok(seed.to_string()),
            Err(_) => Err(refused("seed", "a decimal unsigned 64-bit integer")),
        },
    }
}

fn parameters_of(body: &AnalysisBody) -> Result<Value, ApiError> {
    match &body.parameters {
        None => Ok(json!({})),
        Some(found) if found.is_object() => Ok(found.clone()),
        Some(_) => Err(refused("parameters", "an object")),
    }
}

fn checked_body(body: &AnalysisBody) -> Result<(), ApiError> {
    if !KINDS.contains(&body.kind.as_str()) {
        return Err(refused("kind", "full, validation, monte_carlo or regimes"));
    }
    if body.subject_kind == "run" {
        return Ok(());
    }
    let kind = &body.subject_kind;
    Err(ApiError::unconfigured(format!(
        "a {kind} analysis has no view the worker reads yet"
    )))
}

struct Subject {
    run: Uuid,
    output_path: String,
}

async fn run_subject(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
) -> Result<Subject, ApiError> {
    let [run] = body.subject_ids[..] else {
        return Err(refused("subject_ids", "one run"));
    };
    let pool = state.pool()?;
    let caller = Caller::of(signed);
    if !caller::owns_run(pool, &caller, run).await? {
        return Err(ApiError::not_found());
    }
    let found = runs::by_id(pool, run)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if found.status != "done" {
        let status = &found.status;
        let message = format!("a run is analysed once it is done; it is {status}");
        return Err(ApiError::conflict(message));
    }
    let view = match body.adjustment_id {
        None => BASE_VIEW.to_string(),
        Some(adjustment) if runs::has_adjustment(pool, run, adjustment).await? => {
            adjustment.to_string()
        }
        Some(_) => return Err(ApiError::not_found()),
    };
    let folder = run_folder(Path::new(""), found.owner_id, run);
    let relative = folder.join(ANALYSIS_DIR).join(view);
    let output_path = relative.to_string_lossy().into_owned();
    Ok(Subject { run, output_path })
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<AnalysisBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    checked_body(&body)?;
    let parameters = parameters_of(&body)?;
    let Subject { run, output_path } = run_subject(&state, &signed, &body).await?;
    let seed = seed_of(&body, run)?;
    let id = Uuid::now_v7();
    let owner = signed.user.id;
    let mut transaction = state.pool()?.begin().await?;
    let now = admit(&mut transaction, &state, &signed).await?;
    if let Some(status) = analysis_rows::unfinished_at(&mut transaction, &output_path).await? {
        let message = format!("an analysis of this view is {status}");
        return Err(ApiError::conflict(message));
    }
    let new = NewAnalysis {
        id,
        owner,
        subject_kind: &body.subject_kind,
        subject_ids: &body.subject_ids,
        adjustment: body.adjustment_id,
        kind: &body.kind,
        parameters: &parameters,
        seed: &seed,
        output_path: &output_path,
    };
    analysis_rows::insert(&mut transaction, &new, now).await?;
    let target = json!({ "analysis_id": id });
    let job = queue::enqueue(&mut transaction, Some(owner), Kind::Analysis, &target, now).await?;
    transaction.commit().await?;
    let starts = starts_after(&state, now).await?;
    let answer = json!({ "analysis_id": id, "job_id": job.id, "starts_after_ts": starts });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}
