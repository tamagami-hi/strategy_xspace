use crate::admin::rate_check::{RateCheck, rate_check};
use crate::auth::login::{actor_event, unix_ms};
use crate::auth::session::Admin;
use crate::db::{audit, rate_rows};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::rate_import::{last_digests, target};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::rates::files::{Change, RateFiles, digests, parse};
use ssp_core::rates::plan::{Plan, plan};
use ssp_core::rates::refusal::Refusal;
use std::path::Path;
use time::OffsetDateTime;

const JOB_COLUMNS: &str =
    "id, kind, target, status, last_reason, progress, error, created_at, started_at, finished_at";

async fn last_import(pool: &PgPool, done_only: bool) -> sqlx::Result<Option<JobRow>> {
    let statuses = if done_only {
        "('done')"
    } else {
        "('done', 'failed')"
    };
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select {JOB_COLUMNS} from jobs where kind = 'rate_import' and status in {statuses} \
         order by finished_at desc, id desc limit 1"
    )))
    .fetch_optional(pool)
    .await
}

fn summary_view(progress: &Value) -> Value {
    let newest = &progress["newest_observation"];
    let newest_week = match newest.is_object() {
        true => json!({ "week_ended": newest["week_ended"], "rate_ppb": newest["rate_ppb"] }),
        false => Value::Null,
    };
    json!({
        "sha256": progress["sha256"],
        "newest_week": newest_week,
        "newest_observation": newest,
        "entered": progress["entered"],
        "rewrite": progress["rewrite"],
    })
}

fn run_view(job: &JobRow) -> Value {
    json!({
        "job_id": job.id,
        "status": job.status,
        "finished_ts": job.finished_at.map(unix_ms),
        "error": job.error,
        "summary": job.progress.as_ref().map(|progress| summary_view(&progress.0)),
    })
}

pub struct Findings {
    pub agree: Vec<i64>,
    pub disagreements: Value,
    pub undated: Value,
    pub open: usize,
    pub check: RateCheck,
}

pub fn stored_files(progress: &Value) -> Result<Option<RateFiles>, Refusal> {
    let files = &progress["files"];
    let changes = files["changes"].as_str();
    changes
        .map(|changes| parse(changes, files["observations"].as_str()))
        .transpose()
}

pub fn open_changes(planned: &Plan) -> impl Iterator<Item = &Change> {
    let undated = planned.undated.iter();
    undated
        .filter(|undated| undated.resolved_by.is_none())
        .map(|undated| &undated.change)
}

pub async fn findings(pool: &PgPool, now: OffsetDateTime) -> Result<Findings, ApiError> {
    let last = last_import(pool, true).await?;
    let progress = last.as_ref().and_then(|job| job.progress.as_ref());
    let read = progress
        .map(|progress| stored_files(&progress.0))
        .transpose()
        .map_err(ApiError::internal)?
        .flatten();
    let mut connection = pool.acquire().await?;
    let rows = rate_rows::table(&mut connection).await?;
    let read_at = last.map(|job| job.finished_at.unwrap_or(job.created_at));
    let check = rate_check(&rows, read.as_ref().zip(read_at), now);
    let planned = plan(&rows, &read.unwrap_or_default());
    Ok(Findings {
        agree: planned.agree.iter().map(|agreed| agreed.row_id).collect(),
        open: planned.disagreements.len() + open_changes(&planned).count(),
        disagreements: json!(planned.disagreements),
        undated: json!(planned.undated),
        check,
    })
}

async fn folder_changed(pool: &PgPool, dir: Option<&Path>) -> Result<Value, ApiError> {
    let Some(dir) = dir else {
        return Ok(Value::Null);
    };
    let dir = dir.to_path_buf();
    let on_disk = tokio::task::spawn_blocking(move || digests(&dir))
        .await
        .map_err(ApiError::internal)?;
    Ok(json!(last_digests(pool).await?.as_ref() != Some(&on_disk)))
}

pub async fn state_view(state: &AppState) -> Result<Value, ApiError> {
    let pool = state.pool()?;
    let found = findings(pool, state.clock.now()).await?;
    let last = last_import(pool, false).await?;
    Ok(json!({
        "configured": state.rates_dir.is_some(),
        "last": last.as_ref().map(run_view),
        "waiting": queue::has_pending(pool, Kind::RateImport).await?,
        "folder_changed": folder_changed(pool, state.rates_dir.as_deref()).await?,
        "agree": found.agree,
        "disagreements": found.disagreements,
        "undated": found.undated,
        "open": found.open,
        "check": found.check,
    }))
}

pub async fn status(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    Ok(Json(state_view(&state).await?))
}

pub async fn import_now(
    State(state): State<AppState>,
    Admin(admin): Admin,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let Some(dir) = state.rates_dir.clone() else {
        return Err(ApiError::unconfigured("SSP_RATES_DIR is unset"));
    };
    let pool = state.pool()?;
    if queue::has_pending(pool, Kind::RateImport).await? {
        return Err(ApiError::conflict(
            "a rate import is already waiting or running",
        ));
    }
    let on_disk = tokio::task::spawn_blocking(move || digests(&dir))
        .await
        .map_err(ApiError::internal)?;
    let queued = target(json!({ "asked_by": admin.user.id }), &on_disk);
    let now = state.clock.now();
    let mut transaction = pool.begin().await?;
    let job = queue::enqueue(&mut transaction, None, Kind::RateImport, &queued, now).await?;
    let mut event = actor_event(
        &admin.user,
        "rate_import_requested",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("job");
    event.target_id = Some(job.id.to_string());
    event.detail = Some(target(json!({}), &on_disk));
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "job_id": job.id }))))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let row = rate_rows::rate(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = state.clock.now();
    let mut transaction = pool.begin().await?;
    rate_rows::verify_rate(&mut transaction, id, admin.user.id, now).await?;
    let mut event = actor_event(
        &admin.user,
        "risk_free_rate_verified",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("risk_free_rate");
    event.target_id = Some(id.to_string());
    event.detail = Some(json!({
        "effective_from": row.effective_from.to_string(),
        "rate_ppb": row.rate_ppb,
    }));
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    let row = rate_rows::rate(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(crate::admin::rates::rate_view(&row)))
}
