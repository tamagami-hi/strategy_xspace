use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::session::Admin;
use crate::config::resources;
use crate::db::audit;
use crate::db::key_page::KeyPage;
use crate::db::page::{Page, PageQuery};
use crate::db::settings::{self, SettingRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

fn invalid(problem: &str) -> ApiError {
    ApiError::validation("the setting is refused", vec![detail("value", problem)])
}

fn checked(
    key: &str,
    value: Value,
    builder_jobs: Option<i64>,
    jobs_per_user: Option<i64>,
    profiled: bool,
) -> Result<Value, ApiError> {
    if !settings::KEYS.contains(&key) {
        return Err(ApiError::not_found());
    }
    if key == settings::CACHE_BUDGET {
        return Err(ApiError::validation(
            "change cache_budget_gib through /api/v1/admin/storage/budget",
            vec![detail("key", "the storage route owns cache budget changes")],
        ));
    }
    if key == settings::MARKET_HOURS_HOLD {
        if value.is_boolean() {
            return Ok(value);
        }
        return Err(invalid(
            "true to hold work through the market's session, or false",
        ));
    }
    if key == settings::MCP_ENABLED {
        if value.is_boolean() {
            return Ok(value);
        }
        return Err(invalid("true to let Claude connect, or false"));
    }
    if key == settings::MCP_MAX_CLIENTS {
        if value.is_null()
            || value
                .as_i64()
                .is_some_and(|count| (1..=i64::from(i32::MAX)).contains(&count))
        {
            return Ok(value);
        }
        return Err(invalid(
            "null for no limit, or a positive whole number of connections fitting int32",
        ));
    }
    if key == settings::DEFAULT_QUOTA {
        if settings::quota_bytes(&value).is_some() {
            return Ok(value);
        }
        return Err(invalid(
            "null for no quota, or a whole byte count from 0 through int64",
        ));
    }
    if settings::THREAD_KEYS.contains(&key) {
        let threads = 1..=settings::MOST_THREADS;
        if value.is_null() || value.as_i64().is_some_and(|count| threads.contains(&count)) {
            return Ok(value);
        }
        return Err(invalid(&format!(
            "null for the built-in count, or a whole number of threads from 1 through {}",
            settings::MOST_THREADS
        )));
    }
    let count = value
        .as_i64()
        .filter(|count| (1..=i64::from(i32::MAX)).contains(count))
        .ok_or_else(|| invalid("a positive whole JSON number fitting int32"))?;
    if !profiled
        && let Some(maximum) = resources::maximum(key)
        && count > maximum
    {
        return Err(invalid(&format!(
            "{key} exceeds the measured resource allocation's maximum of {maximum}"
        )));
    }
    let builder_jobs = if key == settings::MAX_BUILDER_JOBS {
        Some(count)
    } else {
        builder_jobs
    };
    let jobs_per_user = if key == settings::MAX_JOBS_PER_USER {
        Some(count)
    } else {
        jobs_per_user
    };
    if matches!(
        key,
        settings::MAX_JOBS_PER_USER | settings::MAX_BUILDER_JOBS
    ) && let (Some(user), Some(global)) = (jobs_per_user, builder_jobs)
        && user > global
    {
        return Err(invalid("max_jobs_per_user may not exceed max_builder_jobs"));
    }
    Ok(value)
}

fn view(row: SettingRow) -> Value {
    let by = match (row.updated_by, row.updated_by_username) {
        (Some(id), Some(username)) => json!({ "id": id, "username": username }),
        _ => Value::Null,
    };
    json!({ "key": row.key, "value": row.value.0, "updated_by": by,
        "updated_ts": row.updated_at.map(unix_ms) })
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page = KeyPage::parse(&query, "settings", settings::is_listed)
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(settings::list(state.pool()?, &page).await?.map(view)))
}

pub async fn change(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(key): Ids<String>,
    Body(body): Body<Value>,
) -> Result<Json<Value>, ApiError> {
    let value = match body {
        Value::Object(mut fields) if fields.len() == 1 => fields.remove("value"),
        _ => None,
    }
    .ok_or_else(|| {
        ApiError::bad_request("the body must be an object with exactly one value field")
    })?;
    let mut transaction = state.pool()?.begin().await?;
    settings::lock(&mut transaction).await?;
    let rows = settings::snapshot(&mut *transaction).await?;
    let limit = |key: &str| {
        rows.iter()
            .find(|row| row.key == key)
            .and_then(|row| row.value.0.as_i64())
    };
    let profiled = rows.iter().any(|row| row.key == settings::JOB_ROOM);
    let value = checked(
        &key,
        value,
        limit(settings::MAX_BUILDER_JOBS),
        limit(settings::MAX_JOBS_PER_USER),
        profiled,
    )?;
    let was = rows
        .into_iter()
        .find(|row| row.key == key)
        .ok_or_else(ApiError::not_found)?;
    if was.value.0 == value {
        transaction.commit().await?;
        return Ok(Json(view(was)));
    }
    let now = settings::set(
        &mut transaction,
        &key,
        &value,
        admin.user.id,
        state.clock.now(),
    )
    .await?;
    let hold_on = (key == settings::MARKET_HOURS_HOLD).then(|| value == Value::Bool(true));
    let mut event = actor_event(
        &admin.user,
        "setting_changed",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("setting");
    event.target_id = Some(key);
    event.detail = Some(json!({ "was": was.value.0, "now": value }));
    audit::record(&mut transaction, &event, state.clock.now()).await?;
    transaction.commit().await?;
    if let Some(on) = hold_on {
        state.replays.hold_switched(on);
    }
    Ok(Json(view(now)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/admin/settings.rs"]
mod tests;
