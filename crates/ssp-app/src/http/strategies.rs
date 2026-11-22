use crate::admin::users::page_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::admin_rows::RowError;
use crate::db::caller::{self, Caller};
use crate::db::page::{Page, PageQuery};
use crate::db::strategies::{self, Change, Deleted, NewStrategy, StrategyRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::catalogue::build::Query;
use ssp_core::spec::issue::Issue;
use ssp_core::spec::read_params::defaults;
use ssp_core::spec::resolve::resolve;
use ssp_core::spec::schema::schema;
use ssp_core::spec::underlying::check_underlying;
use ssp_core::spec::validate::{Validation, validate};
use uuid::Uuid;

pub use crate::db::strategies::NAME_CHARS;

#[derive(Debug, Deserialize)]
pub struct NewBody {
    pub name: String,
    pub description: Option<String>,
    pub spec: Value,
}

#[derive(Debug, Deserialize)]
pub struct SpecBody {
    pub spec: Value,
}

#[derive(Debug, Deserialize)]
pub struct ChangeBody {
    pub name: Option<String>,
    pub description: Option<String>,
    pub archived: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    pub archived: Option<bool>,
    pub owner_id: Option<Uuid>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn issue_view(issue: &Issue) -> Value {
    json!({ "code": issue.code, "path": issue.path, "message": issue.message })
}

fn refused(validation: &Validation) -> ApiError {
    let errors = validation
        .issues
        .iter()
        .filter(|issue| !issue.is_warning())
        .map(|issue| json!({ "path": issue.path, "problem": issue.code, "message": issue.message }))
        .collect();
    ApiError::invalid("the strategy document is refused", errors)
}

fn checked(spec: &Value) -> Result<(Validation, i32), ApiError> {
    let validation = validate(&spec.to_string());
    let Some(document) = validation.document.as_ref().filter(|_| validation.valid()) else {
        return Err(refused(&validation));
    };
    let schema_version = document.schema_version as i32;
    Ok((validation, schema_version))
}

fn name_of(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_CHARS {
        let problem = detail("name", "1 to 200 characters");
        return Err(ApiError::validation(
            "the strategy is refused",
            vec![problem],
        ));
    }
    Ok(name)
}

fn taken(name: &str) -> ApiError {
    ApiError::conflict(format!("a strategy of yours is named {name}"))
}

fn copied_from(row: &StrategyRow) -> Value {
    match (row.copied_from_strategy_id, row.copied_from_version) {
        (Some(strategy_id), Some(version)) => json!({
            "strategy_id": strategy_id,
            "version": version,
            "owner_username": row.copied_from_owner,
        }),
        _ => Value::Null,
    }
}

fn summary(row: &StrategyRow) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "latest_version": row.latest_version,
        "archived": row.archived,
        "updated_ts": unix_ms(row.updated_at),
        "runs": row.runs,
        "copied_from": copied_from(row),
    })
}

async fn detailed(state: &AppState, id: Uuid) -> Result<Value, ApiError> {
    let pool = state.pool()?;
    let row = strategies::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let versions: Vec<Value> = strategies::versions(pool, id)
        .await?
        .into_iter()
        .map(|(version, at)| json!({ "version": version, "created_ts": unix_ms(at) }))
        .collect();
    Ok(json!({
        "id": row.id,
        "name": row.name,
        "description": row.description,
        "latest_version": row.latest_version,
        "archived": row.archived,
        "created_ts": unix_ms(row.created_at),
        "updated_ts": unix_ms(row.updated_at),
        "versions": versions,
        "copied_from": copied_from(&row),
        "owner_username": row.owner_username,
    }))
}

async fn readable(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let caller = Caller::of(signed);
    caller::strategy(state.pool()?, &caller, id, state.clock.now())
        .await?
        .map(|_| ())
        .ok_or_else(ApiError::not_found)
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<ListQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let caller = Caller::of(&signed);
    let owner = caller::list_owner(&caller, query.owner_id).ok_or_else(ApiError::not_found)?;
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let with_archived = query.archived.unwrap_or(false);
    let rows = strategies::list(state.pool()?, owner, with_archived, &page_request(&page)?).await?;
    Ok(Json(rows.map(|row| summary(&row))))
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<NewBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let name = name_of(&body.name)?;
    let (_, schema_version) = checked(&body.spec)?;
    let description = body
        .description
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let strategy = NewStrategy {
        owner: signed.user.id,
        name,
        description,
        spec: &body.spec,
        schema_version,
    };
    let mut transaction = state.pool()?.begin().await?;
    let id = match strategies::create(&mut transaction, &strategy, state.clock.now()).await {
        Ok(id) => id,
        Err(RowError::Taken) => return Err(taken(name)),
        Err(RowError::Database(error)) => return Err(error.into()),
    };
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "version": 1 }))))
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    readable(&state, &signed, id).await?;
    Ok(Json(detailed(&state, id).await?))
}

pub async fn read_version(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, version)): Ids<(Uuid, i32)>,
) -> Result<Json<Value>, ApiError> {
    readable(&state, &signed, id).await?;
    let row = strategies::version(state.pool()?, id, version)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(json!({
        "version": row.version,
        "spec": row.spec.0,
        "schema_version": row.schema_version,
        "created_ts": unix_ms(row.created_at),
    })))
}

pub async fn change(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<ChangeBody>,
) -> Result<Json<Value>, ApiError> {
    let name = body.name.as_deref().map(name_of).transpose()?;
    let change = Change {
        name,
        description: body.description.as_deref().map(str::trim),
        archived: body.archived,
    };
    let mut transaction = state.pool()?.begin().await?;
    let now = state.clock.now();
    match strategies::change(&mut transaction, signed.user.id, id, &change, now).await {
        Ok(true) => {}
        Ok(false) => return Err(ApiError::not_found()),
        Err(RowError::Taken) => return Err(taken(name.unwrap_or_default())),
        Err(RowError::Database(error)) => return Err(error.into()),
    }
    transaction.commit().await?;
    Ok(Json(detailed(&state, id).await?))
}

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    match strategies::delete(&mut transaction, signed.user.id, id).await? {
        Deleted::Gone => {
            transaction.commit().await?;
            Ok(StatusCode::NO_CONTENT)
        }
        Deleted::NotFound => Err(ApiError::not_found()),
        Deleted::Cited => Err(ApiError::conflict(
            "a run, sweep, trial or hold-out cites this strategy: archive it instead",
        )),
    }
}

pub async fn add_version(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<SpecBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (_, schema_version) = checked(&body.spec)?;
    let strategy = NewStrategy {
        owner: signed.user.id,
        name: "",
        description: None,
        spec: &body.spec,
        schema_version,
    };
    let mut transaction = state.pool()?.begin().await?;
    let version = strategies::add_version(&mut transaction, id, &strategy, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "version": version }))))
}

pub async fn check(
    State(state): State<AppState>,
    _: SignedIn,
    Body(body): Body<SpecBody>,
) -> Result<Json<Value>, ApiError> {
    let mut validation = validate(&body.spec.to_string());
    if let Some(document) = &validation.document
        && let Some(catalogue) = state.catalogues.answer(&Query::default())
    {
        let found = check_underlying(document, &catalogue);
        validation.issues.extend(found);
    }
    let Some(document) = validation.document.as_ref().filter(|_| validation.valid()) else {
        return Err(refused(&validation));
    };
    let resolved = resolve(document, &defaults(&document.parameters))
        .map(|resolved| serde_json::to_value(resolved).map_err(ApiError::internal))
        .transpose()?;
    let warnings: Vec<Value> = validation.issues.iter().map(issue_view).collect();
    Ok(Json(
        json!({ "valid": true, "warnings": warnings, "resolved": resolved }),
    ))
}

pub async fn document_schema(_: SignedIn) -> Json<Value> {
    Json(schema())
}
