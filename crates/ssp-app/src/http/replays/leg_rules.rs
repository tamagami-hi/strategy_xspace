use super::alerts::delta_quotes;
use super::{answered, session_of};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use crate::replay::manual::BookAsked;
use crate::replay::refusal::Refusal;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use uuid::Uuid;

const RULES_REFUSED: &str = "rules_refused";

fn refused(refusal: Refusal) -> ApiError {
    match refusal {
        Refusal::Rules(issues) => {
            let details = issues
                .iter()
                .map(|issue| json!({ "code": issue.code, "path": issue.path, "message": issue.message }))
                .collect();
            ApiError::cannot_run(Refusal::Rules(issues).words(), details)
        }
        other => ApiError::book_refused(RULES_REFUSED, other.code(), other.words()),
    }
}

fn reads_delta(rules: Option<&Value>) -> bool {
    let risk = rules.map(|rules| &rules["risk"]);
    let delta = |key: &str| risk.is_some_and(|risk| risk[key]["type"] == "delta");
    delta("stop_loss") || delta("target")
}

async fn ruled(
    state: &AppState,
    signed: &SignedIn,
    (id, leg): (Uuid, u16),
    rules: Option<Value>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(state, signed, id)?;
    let quotes = delta_quotes(state, &handle, reads_delta(rules.as_ref())).await?;
    let loaded = quotes.is_some();
    let asked = BookAsked::Rules { leg, rules, quotes };
    let answer = handle.book(asked).await.map_err(answered)?;
    if loaded && answer.is_ok() {
        handle.keep_quotes();
    }
    answer.map(Json).map_err(refused)
}

pub async fn set_leg_rules(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(ids): Ids<(Uuid, u16)>,
    Body(body): Body<Value>,
) -> Result<Json<Value>, ApiError> {
    ruled(&state, &signed, ids, Some(body)).await
}

pub async fn clear_leg_rules(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(ids): Ids<(Uuid, u16)>,
) -> Result<Json<Value>, ApiError> {
    ruled(&state, &signed, ids, None).await
}
