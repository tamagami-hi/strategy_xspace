use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::analysis_rows::{self, AnalysisRow, NewAnalysis};
use crate::db::caller::{self, Caller};
use crate::http::AppState;
use crate::http::analysis_subject::{Subject, subject_of};
use crate::http::arrow::{Format, format_of, stream_reply};
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::limits::admission::admit;
use crate::http::results::checked;
use crate::jobs::analysis::seed as derived_seed;
use crate::jobs::hold;
use crate::jobs::market_read::{ATTRIBUTION, MARGIN, NO_SPAN_FILES, SMILE, reads_market};
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::results::json::read_json;
use ssp_core::results::plain::{plain_batches, plain_rows};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

pub(crate) const RUN_KINDS: [&str; 7] = [
    "full",
    "validation",
    "monte_carlo",
    "regimes",
    ATTRIBUTION,
    SMILE,
    MARGIN,
];
const SUITE_KINDS: [&str; 2] = ["full", "validation"];
const UNFINISHED: [&str; 3] = ["queued", "claimed", "running"];
const REPORT: &str = "report.json";
pub(super) const MANIFEST: &str = "manifest.json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisBody {
    pub(super) subject_kind: String,
    pub(super) subject_ids: Vec<Uuid>,
    pub(super) adjustment_id: Option<Uuid>,
    pub(super) kind: String,
    #[serde(default)]
    parameters: Option<Value>,
    seed: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TableQuery {
    format: Option<String>,
}

const ONCE_PER_RUN: &str =
    "absent: an attribution is worked out once per run, on its base view, and every view reads it";

pub(super) fn refused(path: &str, problem: &str) -> ApiError {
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
    Ok(hold.starts_after().map(unix_ms))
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
    let now = state.clock.now();
    for subject in &row.subject_ids {
        let found = match row.subject_kind.as_str() {
            "sweep" => caller::sweep(pool, &caller, *subject, now).await?,
            _ => caller::run(pool, &caller, *subject, now).await?,
        };
        found.ok_or_else(ApiError::not_found)?;
    }
    Ok(row)
}

fn written(folder: &Path, id: Uuid) -> bool {
    let manifest: Option<Value> = read_json(&folder.join(MANIFEST)).ok();
    manifest.is_some_and(|manifest| manifest["analysis_id"].as_str() == Some(&id.to_string()))
}

fn own_report(folder: &Path, id: Uuid) -> Option<Value> {
    written(folder, id).then(|| read_json(&folder.join(REPORT)).ok())?
}

fn summed(row: &AnalysisRow, key: &str) -> Option<Value> {
    let listed = &row.summary.as_ref()?.0[key];
    listed.is_array().then(|| listed.clone())
}

fn listed(row: &AnalysisRow, folder: &Path, key: &str) -> Option<Value> {
    if !written(folder, row.id) {
        return None;
    }
    match summed(row, key) {
        Some(names) => Some(names),
        None => Some(read_json::<Value>(&folder.join(REPORT)).ok()?[key].clone()),
    }
}

fn no_outputs(row: &AnalysisRow) -> ApiError {
    match UNFINISHED.contains(&row.status.as_str()) {
        true => ApiError::conflict(format!("the analysis is {}", row.status)),
        false => ApiError::not_found(),
    }
}

struct Outputs {
    folder: PathBuf,
    row: AnalysisRow,
}

async fn outputs(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<Outputs, ApiError> {
    let row = readable(state, signed, id).await?;
    let folder = data_of(state)?.join(&row.output_path);
    match written(&folder, id) {
        true => Ok(Outputs { folder, row }),
        false => Err(no_outputs(&row)),
    }
}

impl Outputs {
    fn lists(&self, key: &str, name: &str) -> Result<(), ApiError> {
        let names = listed(&self.row, &self.folder, key).ok_or_else(|| no_outputs(&self.row))?;
        names
            .as_array()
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
    let folder = data_of(&state)?.join(&row.output_path);
    let listed = |key: &str| listed(&row, &folder, key).unwrap_or_else(|| json!([]));
    let (figures, tables) = (listed("figures"), listed("tables"));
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
        "figures": figures,
        "tables": tables,
    })))
}

pub async fn report(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = readable(&state, &signed, id).await?;
    let folder = data_of(&state)?.join(&row.output_path);
    let report = own_report(&folder, id).ok_or_else(|| no_outputs(&row))?;
    Ok(Json(report))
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

fn seed_of(body: &AnalysisBody, subject: &Subject) -> Result<String, ApiError> {
    let derived = || derived_seed(subject.id, subject.beside, &body.kind).to_string();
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
    let kinds: &[&str] = match body.subject_kind.as_str() {
        "run" => &RUN_KINDS,
        "sweep" | "compare" => &SUITE_KINDS,
        _ => return Err(refused("subject_kind", "run, sweep or compare")),
    };
    if !kinds.contains(&body.kind.as_str()) {
        return Err(refused("kind", &kinds.join(", ")));
    }
    if body.kind == ATTRIBUTION && body.adjustment_id.is_some() {
        return Err(refused("adjustment_id", ONCE_PER_RUN));
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<AnalysisBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    checked_body(&body)?;
    let parameters = parameters_of(&body)?;
    let id = Uuid::now_v7();
    let subject = subject_of(&state, &signed, &body, id).await?;
    if body.kind == MARGIN && state.span_dir.is_none() {
        return Err(ApiError::unconfigured(NO_SPAN_FILES));
    }
    let seed = seed_of(&body, &subject)?;
    let output_path = subject.output_path;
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
    let kind = match reads_market(&body.kind) {
        true => Kind::MarketRead,
        false => Kind::Analysis,
    };
    let job = queue::enqueue(&mut transaction, Some(owner), kind, &target, now).await?;
    transaction.commit().await?;
    let starts = starts_after(&state, now).await?;
    let answer = json!({ "analysis_id": id, "job_id": job.id, "starts_after_ts": starts });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}
