use crate::admin::users::page_request;
use crate::auth::login::unix_ms;
use crate::auth::session::SignedIn;
use crate::db::analysis_list::{self, ListedAnalysis};
use crate::db::caller::Caller;
use crate::db::page::{Page, PageQuery};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use uuid::Uuid;

pub fn subjects(ids: &[Uuid], names: &[Option<String>]) -> Vec<Value> {
    ids.iter()
        .zip(names)
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect()
}

fn view(row: ListedAnalysis) -> Value {
    let subjects = subjects(&row.subject_ids, &row.subject_names);
    json!({
        "id": row.id,
        "kind": row.kind,
        "status": row.status,
        "subject_kind": row.subject_kind,
        "subjects": subjects,
        "adjustment_id": row.adjustment_id,
        "owner": { "username": row.owner_username },
        "created_ts": unix_ms(row.created_at),
        "finished_ts": row.finished_at.map(unix_ms),
    })
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let caller = Caller::of(&signed);
    let request = page_request(&query)?;
    let page = analysis_list::newest_first(state.pool()?, &caller, &request).await?;
    Ok(Json(page.map(view)))
}
