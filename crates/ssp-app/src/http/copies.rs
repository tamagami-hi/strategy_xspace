use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::strategies::copies::{self, CopyError, CopyTo};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyBody {
    pub grantee_username: String,
    pub version: Option<i32>,
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<CopyBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if body.version.is_some_and(|version| version < 1) {
        return Err(ApiError::validation(
            "the copy is refused",
            vec![detail("version", "a stored version from 1")],
        ));
    }
    if body.grantee_username.contains('\0') {
        return Err(ApiError::validation(
            "the copy is refused",
            vec![detail("grantee_username", "no NUL character")],
        ));
    }
    let caller = Caller::of(&signed);
    let requested = CopyTo {
        source: id,
        grantee_username: &body.grantee_username,
        version: body.version,
    };
    let mut transaction = state.pool()?.begin().await?;
    let id = match copies::copy(&mut transaction, &caller, &requested, state.clock.now()).await {
        Ok(id) => id,
        Err(CopyError::NotFound | CopyError::NoSuchUser) => return Err(ApiError::not_found()),
        Err(CopyError::Database(error)) => return Err(error.into()),
    };
    transaction.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"strategy_id": id, "version": 1})),
    ))
}
