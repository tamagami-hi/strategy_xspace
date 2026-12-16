use crate::admin::market::days_by_source;
use crate::auth::login::{actor_event, detail};
use crate::auth::session::{Admin, SignedIn};
use crate::db::{audit, settings};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::jobs::queue::{self, Kind};
use crate::jobs::transcode::{self, bytes_of, parse_date};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use ssp_core::store::budget::{Enforced, StoredDay};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use time::{Date, OffsetDateTime};

const MAX_BUDGET_GIB: i64 = 1 << 33;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub cache_budget_gib: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eviction {
    pub dates: Vec<String>,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the request is refused", vec![detail(path, problem)])
}

fn cache_of(state: &AppState) -> Result<PathBuf, ApiError> {
    state
        .cache_dir
        .clone()
        .ok_or_else(|| ApiError::unconfigured("SSP_CACHE_DIR is unset, so nothing is stored"))
}

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)
}

fn enforced_view(enforced: &Enforced) -> Value {
    let named = |dates: &[Date]| dates.iter().map(Date::to_string).collect::<Vec<_>>();
    json!({
        "used_bytes": enforced.used_bytes,
        "evicted": named(&enforced.evicted),
        "pinned": named(&enforced.pinned),
    })
}

fn day_view(day: &StoredDay) -> Value {
    json!({
        "date": day.date.to_string(),
        "bytes": day.bytes,
        "last_replayed_ts": day.last_replayed_ns / 1_000_000,
    })
}

pub async fn store_view(state: &AppState) -> Result<Value, ApiError> {
    let budget = settings::cache_budget_gib(state.pool()?).await?;
    let days = match state.cache_dir.clone() {
        Some(cache) => {
            off_the_runtime(move || transcode::days_of(&cache).map_err(|e| e.to_string())).await?
        }
        None => Vec::new(),
    };
    Ok(json!({
        "configured": state.cache_dir.is_some() && budget.is_some(),
        "budget_gib": budget,
        "used_bytes": days.iter().map(|day| day.bytes).sum::<u64>(),
        "stored_days": days.len(),
        "days": days.iter().map(day_view).collect::<Vec<_>>(),
    }))
}

fn disk_view(path: &Path) -> Value {
    match rustix::fs::statvfs(path) {
        Ok(found) => json!({
            "path": path.display().to_string(),
            "free_bytes": found.f_bavail * found.f_frsize,
            "total_bytes": found.f_blocks * found.f_frsize,
        }),
        Err(error) => {
            tracing::warn!("storage: {} not measured: {error}", path.display());
            json!({ "path": path.display().to_string(), "free_bytes": null, "total_bytes": null })
        }
    }
}

pub async fn overview(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let folders = [state.app_data.as_ref(), state.cache_dir.as_ref()];
    let disks: Vec<Value> = folders
        .into_iter()
        .flatten()
        .map(|folder| disk_view(folder))
        .collect();
    let store = store_view(&state).await?;
    let memory = crate::memory::memory_view(Path::new(crate::memory::CGROUP_ROOT));
    Ok(Json(
        json!({ "store": store, "disks": disks, "memory": memory }),
    ))
}

async fn record(
    connection: &mut PgConnection,
    admin: &SignedIn,
    action: &str,
    change: Value,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some("store");
    event.detail = Some(change);
    audit::record(connection, &event, now).await
}

pub async fn set_budget(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(body): Body<Budget>,
) -> Result<Json<Value>, ApiError> {
    let cache = cache_of(&state)?;
    let gib = body
        .cache_budget_gib
        .as_i64()
        .filter(|gib| (0..=MAX_BUDGET_GIB).contains(gib))
        .ok_or_else(|| refused("cache_budget_gib", "a whole number of GiB from 0"))?;
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let was = settings::cache_budget_gib(&mut *transaction).await?;
    let value = json!(gib);
    settings::set(
        &mut transaction,
        settings::CACHE_BUDGET,
        &value,
        admin.user.id,
        now,
    )
    .await?;
    let change = json!({ "cache_budget_gib": gib, "was": was });
    record(
        &mut transaction,
        &admin,
        "cache_budget_changed",
        change,
        now,
    )
    .await?;
    transaction.commit().await?;
    let enforced = off_the_runtime(move || {
        transcode::enforce(&cache, bytes_of(gib)).map_err(|e| e.to_string())
    })
    .await?;
    let mut answer = enforced_view(&enforced);
    answer["cache_budget_gib"] = value;
    Ok(Json(answer))
}

fn range_of(range: &Range) -> Result<(Date, Date), ApiError> {
    let from = parse_date(&range.from).ok_or_else(|| refused("from", "not a date"))?;
    let to = parse_date(&range.to).ok_or_else(|| refused("to", "not a date"))?;
    if from > to {
        return Err(refused("to", "before from"));
    }
    Ok((from, to))
}

pub async fn transcode(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(range): Body<Range>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (from, to) = range_of(&range)?;
    cache_of(&state)?;
    let archive = state
        .sources
        .as_ref()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?
        .archive
        .clone();
    if settings::cache_budget_gib(state.pool()?).await?.is_none() {
        return Err(ApiError::unconfigured(
            "cache_budget_gib is not set, so nothing is transcoded",
        ));
    }
    let days = off_the_runtime(move || days_by_source(&archive).map_err(|e| e.to_string())).await?;
    let dates: BTreeSet<Date> = days.into_values().flatten().collect();
    let dates: Vec<String> = dates.range(from..=to).map(Date::to_string).collect();
    if dates.is_empty() {
        return Err(refused("from", "the archive holds no day in the range"));
    }
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let target = json!({ "dates": dates });
    let job = queue::enqueue(&mut transaction, None, Kind::Transcode, &target, now).await?;
    let change = json!({ "from": range.from, "to": range.to, "days": dates.len() });
    record(
        &mut transaction,
        &admin,
        "store_transcode_requested",
        change,
        now,
    )
    .await?;
    transaction.commit().await?;
    let answer = json!({ "job_id": job.id, "days": dates.len() });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}

pub async fn evict(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(body): Body<Eviction>,
) -> Result<Json<Value>, ApiError> {
    let cache = cache_of(&state)?;
    let dates: Option<Vec<Date>> = body.dates.iter().map(|text| parse_date(text)).collect();
    let dates = dates.ok_or_else(|| refused("dates", "each one a date"))?;
    let enforced =
        off_the_runtime(move || transcode::evict(&cache, &dates).map_err(|e| e.to_string()))
            .await?;
    let answer = enforced_view(&enforced);
    let now = state.clock.now();
    let mut connection = state.pool()?.acquire().await?;
    record(
        &mut connection,
        &admin,
        "store_evicted",
        answer.clone(),
        now,
    )
    .await?;
    Ok(Json(answer))
}
