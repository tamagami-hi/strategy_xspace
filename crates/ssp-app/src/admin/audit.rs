use crate::auth::login::unix_ms;
use crate::auth::session::Admin;
use crate::db::audit::{self, AuditRow, Filter};
use crate::db::key_page::KeyPage;
use crate::db::page::{Page, PageQuery};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Default, Deserialize)]
pub struct AuditQuery {
    pub action: Option<String>,
    pub actor: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn filter(text: Option<String>, name: &str) -> Result<Option<String>, ApiError> {
    let Some(text) = text else {
        return Ok(None);
    };
    let text = text.trim();
    if text.is_empty() || text.contains('\0') {
        return Err(ApiError::bad_request(format!(
            "{name} must be nonempty and contain no NUL character"
        )));
    }
    Ok(Some(text.to_string()))
}

fn view(row: AuditRow) -> Value {
    json!({
        "id": row.id,
        "at_ts": unix_ms(row.at),
        "actor_id": row.actor_id,
        "actor_username": row.actor_username,
        "action": row.action,
        "target_kind": row.target_kind,
        "target_id": row.target_id,
        "target_name": row.target_name,
        "access_email": row.access_email,
        "address": row.address,
        "detail": row.detail,
    })
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<AuditQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page = KeyPage::parse(
        &PageQuery {
            limit: query.limit,
            cursor: query.cursor,
        },
        "audit_events",
        |id| {
            !id.is_empty()
                && id.bytes().all(|byte| byte.is_ascii_digit())
                && id.parse::<i64>().is_ok_and(|id| id > 0)
        },
    )
    .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let action = filter(query.action, "action")?;
    let actor = filter(query.actor, "actor")?.map(|actor| actor.to_lowercase());
    let filter = Filter {
        action: action.as_deref(),
        actor: actor.as_deref(),
    };
    Ok(Json(
        audit::list(state.pool()?, &page, filter).await?.map(view),
    ))
}
