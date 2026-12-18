use crate::admin::users::page_request;
use crate::auth::login::{actor_event, unix_ms};
use crate::auth::session::Admin;
use crate::db::audit;
use crate::db::jobs::{self, EveryJob, Filter};
use crate::db::page::{Page, PageQuery};
use crate::db::usage;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::jobs::view;
use crate::jobs::analysis;
use crate::jobs::builder::{self, RunEnd};
use crate::jobs::hold::{self, Hold};
use crate::jobs::sweep::sweep_of;
use crate::jobs::sweep_end::{self, SweepEnd};
use crate::jobs::titles::named;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Default, Deserialize)]
pub struct EveryQuery {
    pub status: Option<String>,
    pub owner_id: Option<Uuid>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn name_of(row: &EveryJob) -> Option<String> {
    match (&row.analysis_kind, &row.name) {
        (Some(kind), Some(name)) => Some(named(&row.job.kind, kind, name)),
        _ => row.name.clone(),
    }
}

fn every_view(row: &EveryJob, hold: &Hold) -> Value {
    let mut job = view(&row.job, hold);
    let owner = match (row.owner_id, &row.owner_username) {
        (Some(id), Some(username)) => json!({ "id": id, "username": username }),
        _ => Value::Null,
    };
    job["owner"] = owner;
    job["name"] = json!(name_of(row));
    job
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<EveryQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let pool = state.pool()?;
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let filter = Filter {
        status: query.status.as_deref(),
        owner: query.owner_id,
    };
    let rows = jobs::every(pool, filter, &page_request(&page)?).await?;
    let hold = hold::current(pool, state.clock.now())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(rows.map(|row| every_view(&row, &hold))))
}

pub async fn cancel(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<Uuid>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let row = jobs::locked(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let at_once = match row.job.status.as_str() {
        "queued" | "claimed" => {
            let cancelled = jobs::cancel_unstarted(&mut transaction, id, now).await?;
            if let Some(run) = builder::run_of(&cancelled) {
                builder::mirror(&mut transaction, run, RunEnd::Cancelled, now).await?;
            }
            if let Some(sweep) = sweep_of(&cancelled) {
                let data = state.app_data.as_deref();
                let end = SweepEnd::Cancelled;
                sweep_end::mirror(&mut transaction, data, sweep, end, now).await?;
            }
            if let Some(analysis) = analysis::analysis_of(&cancelled) {
                analysis::mirror(
                    &mut transaction,
                    state.app_data.as_deref(),
                    analysis,
                    &cancelled,
                    now,
                )
                .await?;
            }
            true
        }
        "running" => {
            jobs::ask_to_stop(&mut transaction, id).await?;
            false
        }
        _ => return Err(ApiError::conflict("the job has already finished")),
    };
    let mut event = actor_event(
        &admin.user,
        "job_cancelled",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("job");
    event.target_id = Some(id.to_string());
    event.detail = Some(json!({
        "kind": row.job.kind,
        "owner": row.owner_username,
        "cancelled": at_once,
    }));
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    let body = json!({ "job_id": id, "cancelled": at_once });
    Ok((StatusCode::ACCEPTED, Json(body)))
}

pub async fn usage(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = usage::usage(state.pool()?).await?;
    let items: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "user": { "id": row.id, "username": row.username },
                "storage_bytes": row.storage_bytes,
                "storage_known": row.storage_known,
                "runs": row.runs,
                "sweeps": row.sweeps,
                "analyses": row.analyses,
                "running_jobs": row.running_jobs,
                "last_login_ts": row.last_login_at.map(unix_ms),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}
