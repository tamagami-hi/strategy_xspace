use crate::auth::login::{actor_event, detail};
use crate::auth::session::Admin;
use crate::db::audit;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::layout::parse_date;
use ssp_core::registry::error::RegistryError;
use ssp_core::registry::withdrawn::{
    Selection, WithdrawError, Withdrawn, read_withdrawn, withdraw as list_withdrawn,
};
use std::path::PathBuf;

const MAX_REASON_CHARS: usize = 500;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Withdrawal {
    pub from: String,
    pub to: String,
    pub source: Option<String>,
    pub reason: String,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the withdrawal is refused", vec![detail(path, problem)])
}

fn selection_of(body: Withdrawal) -> Result<Selection, ApiError> {
    let from = parse_date(&body.from).ok_or_else(|| refused("from", "a date, YYYY-MM-DD"))?;
    let to = parse_date(&body.to).ok_or_else(|| refused("to", "a date, YYYY-MM-DD"))?;
    if to < from {
        return Err(refused("to", "on or after from"));
    }
    if body
        .source
        .as_deref()
        .is_some_and(|source| source.trim().is_empty())
    {
        return Err(refused(
            "source",
            "a source the registry holds, or left out",
        ));
    }
    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_CHARS {
        return Err(refused("reason", "1 to 500 characters"));
    }
    Ok(Selection {
        from,
        to,
        source: body.source,
        reason: reason.to_string(),
    })
}

pub fn withdrawn_view(withdrawn: &Withdrawn) -> Value {
    json!(withdrawn.source_days)
}

pub async fn withdrawn_of(folder: PathBuf) -> Result<Result<Withdrawn, String>, ApiError> {
    tokio::task::spawn_blocking(move || read_withdrawn(&folder))
        .await
        .map_err(ApiError::internal)
}

fn refusal(error: WithdrawError) -> ApiError {
    match error {
        WithdrawError::NoneRegistered(_) => refused("from", &error.to_string()),
        WithdrawError::Registry(RegistryError::Locked(_)) => ApiError::conflict(
            "a registry check holds the registry: list the days again when it has ended",
        ),
        other => ApiError::internal(other),
    }
}

pub async fn withdraw(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(body): Body<Withdrawal>,
) -> Result<Json<Value>, ApiError> {
    let Some(sources) = &state.sources else {
        return Err(ApiError::unconfigured("the archive is not configured"));
    };
    let selection = selection_of(body)?;
    let folder = sources.registry.clone();
    let asked = selection.clone();
    let listed = tokio::task::spawn_blocking(move || list_withdrawn(&folder, &asked))
        .await
        .map_err(ApiError::internal)?
        .map_err(refusal)?;
    let mut event = actor_event(
        &admin.user,
        "registry_withdrawn",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("registry");
    event.detail = Some(json!({
        "from": selection.from.to_string(),
        "to": selection.to.to_string(),
        "source": selection.source,
        "reason": selection.reason,
        "listed": listed.listed.len(),
    }));
    let mut connection = state.pool()?.acquire().await?;
    audit::record(&mut connection, &event, state.clock.now()).await?;
    Ok(Json(json!({
        "listed": listed.listed.len(),
        "withdrawn": withdrawn_view(&listed.withdrawn),
    })))
}
