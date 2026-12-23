use crate::admin::rate_import;
use crate::admin::storage::store_view;
use crate::auth::login::{actor_event, unix_ms};
use crate::auth::session::Admin;
use crate::db::jobs::{self, Ended};
use crate::db::source_days::SourceSums;
use crate::db::{audit, rate_rows, source_days};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::{INDICES, MatrixKind, list_chain_days, list_matrix_days};
use ssp_core::scan::source_of;
use ssp_core::scan::{ScanKind, ScanState};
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

fn sources_of(days: BTreeMap<String, Vec<Date>>, sums: &[SourceSums]) -> Vec<Value> {
    days.into_iter()
        .map(|(source, dates)| {
            let none = SourceSums::default();
            let summed = sums
                .iter()
                .find(|sum| sum.source == source)
                .unwrap_or(&none);
            json!({
                "source": source,
                "days": dates.len(),
                "accepted": summed.accepted,
                "refused": summed.refused,
                "left_out": summed.left_out,
                "frames": summed.frames,
                "refused_frames": summed.refused_frames,
                "duplicates": summed.duplicates,
                "axis_untrusted_days": summed.axis_untrusted_days,
                "schema_version": summed.lowest_schema_version,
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

async fn scan_view(pool: &PgPool) -> Result<Value, ApiError> {
    let counts = source_days::counts(pool)
        .await
        .map_err(ApiError::internal)?;
    let mut by_kind = serde_json::Map::new();
    for kind in ScanKind::ALL {
        let mut states = serde_json::Map::new();
        for state in ScanState::ALL {
            let found = counts
                .iter()
                .find(|count| count.kind == kind && count.state == state);
            states.insert(
                state.name().to_string(),
                json!(found.map_or(0, |count| count.days)),
            );
        }
        by_kind.insert(kind.name().to_string(), Value::Object(states));
    }
    let last_scan = jobs::last_ended(pool, Kind::MarketScan).await?;
    Ok(json!({
        "source_days": by_kind,
        "last_scan": last_scan.map(ended_view),
    }))
}

async fn archive_view(pool: &PgPool, archive: PathBuf) -> Result<Value, ApiError> {
    let days = tokio::task::spawn_blocking(move || days_by_source(&archive))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    let sums = source_days::by_source(pool).await?;
    Ok(json!({ "sources": sources_of(days, &sums) }))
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

async fn candles_view(root: Option<&Path>) -> Value {
    let available = match root {
        Some(root) => tokio::fs::read_dir(root).await.is_ok(),
        None => false,
    };
    json!({ "configured": root.is_some(), "available": available })
}

pub async fn overview(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let (scan, archive) = match &state.sources {
        Some(sources) => {
            let archive = archive_view(pool, sources.archive.clone()).await?;
            (scan_view(pool).await?, archive)
        }
        None => (Value::Null, Value::Null),
    };
    let last = jobs::last_ended(pool, Kind::LotRefresh).await?;
    let rate_import = rate_import::state_view(&state).await?;
    Ok(Json(json!({
        "scan": scan,
        "archive": archive,
        "store": store_view(&state).await?,
        "candles": candles_view(state.candles_dir.as_deref()).await,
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

pub async fn market_scan(
    State(state): State<AppState>,
    Admin(admin): Admin,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if state.sources.is_none() {
        return Err(ApiError::unconfigured("the archive is not configured"));
    }
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let target = json!({});
    let job = queue::enqueue(&mut transaction, None, Kind::MarketScan, &target, now).await?;
    let mut event = actor_event(
        &admin.user,
        "market_scan_requested",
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
