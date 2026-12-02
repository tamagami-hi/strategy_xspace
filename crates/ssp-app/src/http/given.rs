use crate::admin::users::page_request;
use crate::auth::login::unix_ms;
use crate::auth::session::SignedIn;
use crate::db::page::{Page, PageQuery};
use crate::db::share_lists::{self, GivenRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

pub fn view(row: GivenRow) -> Value {
    let source = row
        .source_id
        .map(|id| json!({ "id": id, "name": row.source_name, "version": row.source_version }));
    json!({
        "kind": row.kind,
        "subject": { "id": row.subject_id, "name": row.subject_name },
        "source": source,
        "owner": { "id": row.owner_id, "username": row.owner_username },
        "receiver": { "id": row.receiver_id, "username": row.receiver_username },
        "created_ts": unix_ms(row.created_at),
    })
}

pub fn listed(page: Page<GivenRow>) -> Json<Page<Value>> {
    Json(page.map(view))
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let request = page_request(&query)?;
    let page = share_lists::given_by(state.pool()?, signed.user.id, &request).await?;
    Ok(listed(page))
}
