use crate::admin::rate_import;
use crate::admin::storage::store_view;
use crate::admin::withdrawn::{withdrawn_of, withdrawn_view};
use crate::auth::login::{actor_event, unix_ms};
use crate::auth::session::Admin;
use crate::db::jobs::{self, Ended};
use crate::db::{audit, rate_rows};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::jobs::queue::{self, Kind};
use crate::jobs::registry::REBUILD_CHECK;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::{INDICES, MatrixKind, list_chain_days, list_matrix_days};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use time::{Date, OffsetDateTime};

pub fn days_by_source(archive: &Path) -> io::Result<BTreeMap<String, Vec<Date>>> {
    let mut days: BTreeMap<String, Vec<Date>> = BTreeMap::new();
    if archive.join(INDICES).is_dir() {
        for day in list_chain_days(archive, None)?.days {
            days.entry(source_of(day.underlying))
                .or_default()
                .push(day.date);
        }
    }
    for kind in MatrixKind::ALL {
        if archive.join(kind.folder()).is_dir() {
            let dates = list_matrix_days(archive, kind)?.days.into_iter();
            let found = dates.map(|day| day.date).collect();
            days.insert(kind.folder().to_string(), found);
        }
    }
    Ok(days)
}

fn sources_of(days: BTreeMap<String, Vec<Date>>, registry: &Registry) -> Vec<Value> {
    days.into_iter()
        .map(|(source, dates)| {
            json!({
                "source": source,
                "days": dates.len(),
                "registered": registry.source_days(&source).count(),
                "first_date": dates.iter().min().map(Date::to_string),
                "last_date": dates.iter().max().map(Date::to_string),
            })
        })
        .collect()
}

fn ended_view(ended: Ended) -> Value {
    json!({
        "status": ended.status,
        "finished_ts": unix_ms(ended.finished_at),
        "error": ended.error,
    })
}

fn rebuild_view(ended: Ended) -> Value {
    let summary = ended.summary.map(|summary| summary.0).unwrap_or_default();
    let mut rebuild = summary["rebuild"].clone();
    rebuild["finished_ts"] = json!(unix_ms(ended.finished_at));
    rebuild
}

async fn registry_view(
    pool: &PgPool,
    registry: &Registry,
    folder: PathBuf,
) -> Result<Value, ApiError> {
    let last_check = jobs::last_ended(pool, Kind::RegistryCheck).await?;
    let last_rebuild = jobs::last_rebuild(pool).await?;
    let (withdrawn, withdrawn_problem) = match withdrawn_of(folder).await? {
        Ok(withdrawn) => (withdrawn_view(&withdrawn), Value::Null),
        Err(problem) => (Value::Null, json!(problem)),
    };
    Ok(json!({
        "ids": registry.assigned(),
        "last_check": last_check.map(ended_view),
        "last_rebuild": last_rebuild.map(rebuild_view),
        "withdrawn": withdrawn,
        "withdrawn_problem": withdrawn_problem,
    }))
}

async fn archive_view(archive: PathBuf, registry: &Registry) -> Result<Value, ApiError> {
    let days = tokio::task::spawn_blocking(move || days_by_source(&archive))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    Ok(json!({ "sources": sources_of(days, registry) }))
}

async fn rate_view(pool: &PgPool, now: OffsetDateTime) -> Result<Value, ApiError> {
    let newest = rate_rows::newest_rate(pool).await?;
    Ok(newest.map_or(Value::Null, |rate| {
        json!({
            "effective_from": rate.effective_from.to_string(),
            "rate_ppb": rate.rate_ppb,
            "entered_ts": unix_ms(rate.entered_at),
            "age_days": (now - rate.entered_at).whole_days(),
            "source": rate.source,
            "verified": rate.verified,
        })
    }))
}

pub async fn overview(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let (registry, archive) = match &state.sources {
        Some(sources) => {
            let held = state.catalogues.registry().unwrap_or_default();
            let archive = archive_view(sources.archive.clone(), &held).await?;
            let folder = sources.registry.clone();
            (registry_view(pool, &held, folder).await?, archive)
        }
        None => (Value::Null, Value::Null),
    };
    let last = jobs::last_ended(pool, Kind::LotRefresh).await?;
    let rate_import = rate_import::state_view(&state).await?;
    Ok(Json(json!({
        "registry": registry,
        "archive": archive,
        "store": store_view(&state).await?,
        "candles": { "available": false },
        "risk_free_rate": rate_view(pool, state.clock.now()).await?,
        "rate_import": {
            "configured": rate_import["configured"],
            "last": rate_import["last"],
            "folder_changed": rate_import["folder_changed"],
            "open": rate_import["open"],
        },
        "lot_refresh": {
            "configured": state.lot_refresh_configured,
            "last": last.map(|ended| {
                let summary = ended.summary.clone().map(|summary| summary.0);
                let mut view = ended_view(ended);
                view["summary"] = json!(summary);
                view
            }),
        },
    })))
}

pub async fn registry_check(
    State(state): State<AppState>,
    Admin(admin): Admin,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if state.sources.is_none() {
        return Err(ApiError::unconfigured("the archive is not configured"));
    }
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let target = json!({ REBUILD_CHECK: true });
    let job = queue::enqueue(&mut transaction, None, Kind::RegistryCheck, &target, now).await?;
    let mut event = actor_event(
        &admin.user,
        "registry_check_requested",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("job");
    event.target_id = Some(job.id.to_string());
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "job_id": job.id }))))
}

pub async fn lot_refresh(
    State(state): State<AppState>,
    Admin(admin): Admin,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if !state.lot_refresh_configured {
        return Err(ApiError::unconfigured("SSP_LOT_MASTER_URL is unset"));
    }
    let pool = state.pool()?;
    if queue::has_pending(pool, Kind::LotRefresh).await? {
        return Err(ApiError::conflict(
            "a lot refresh is already waiting or running",
        ));
    }
    let now = state.clock.now();
    let date = now.to_offset(IST).date();
    let mut transaction = pool.begin().await?;
    let target = json!({ "after_close": date.to_string() });
    let job = queue::enqueue(&mut transaction, None, Kind::LotRefresh, &target, now).await?;
    let mut event = actor_event(
        &admin.user,
        "lot_refresh_requested",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("job");
    event.target_id = Some(job.id.to_string());
    event.detail = Some(target);
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "job_id": job.id }))))
}
