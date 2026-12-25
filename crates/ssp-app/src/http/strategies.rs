use crate::admin::users::ordered_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::admin_rows::RowError;
use crate::db::caller::{self, Caller, ReadAs};
use crate::db::holdouts::{self, LockedDates};
use crate::db::page::{Order, Page, PageQuery};
use crate::db::strategies::{self, Change, Listed, NewStrategy, StrategyRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::backtest::one_minute_reason;
use ssp_core::backtest::splits::reads_derivatives;
use ssp_core::catalogue::build::Query;
use ssp_core::spec::issue::Issue;
use ssp_core::spec::read_alone::read_alone;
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
    pub q: Option<String>,
    pub order: Option<Order>,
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
        "underlyings": row.underlyings,
        "copied_from": copied_from(row),
    })
}

fn dated(row: &StrategyRow) -> Value {
    let mut strategy = summary(row);
    strategy["created_ts"] = json!(unix_ms(row.created_at));
    strategy
}

fn lock_view(lock: &LockedDates) -> Value {
    json!({
        "strategy_id": lock.strategy_id,
        "strategy_name": lock.strategy_name,
        "from_date": lock.from_date.to_string(),
        "to_date": lock.to_date.to_string(),
    })
}

async fn locks_told(state: &AppState, id: Uuid, to: ReadAs) -> Result<Value, ApiError> {
    if to != ReadAs::Owner {
        return Ok(Value::Null);
    }
    let locks = holdouts::locks_on(state.pool()?, id).await?;
    Ok(locks.iter().map(lock_view).collect())
}

async fn detailed(state: &AppState, id: Uuid, to: ReadAs) -> Result<Value, ApiError> {
    let pool = state.pool()?;
    let row = strategies::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let versions: Vec<Value> = strategies::versions(pool, id)
        .await?
        .into_iter()
        .map(|row| {
            json!({
                "version": row.version,
                "created_ts": unix_ms(row.created_at),
                "underlying": row.underlying,
            })
        })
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
        "locked_holdouts": locks_told(state, id, to).await?,
    }))
}

async fn readable(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<ReadAs, ApiError> {
    let caller = Caller::of(signed);
    caller::strategy(state.pool()?, &caller, id, state.clock.now())
        .await?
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
    let order = query.order.unwrap_or_default();
    let request = ordered_request(page, order)?;
    let listed = Listed {
        with_archived: query.archived.unwrap_or(false),
        named: query.q.as_deref(),
    };
    let rows = strategies::list(state.pool()?, owner, listed, order, &request).await?;
    let shown = query
        .order
        .map_or(summary as fn(&StrategyRow) -> Value, |_| dated);
    Ok(Json(rows.map(|row| shown(&row))))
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
    let to = readable(&state, &signed, id).await?;
    Ok(Json(detailed(&state, id, to).await?))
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
    let document = read_alone(&row.spec.0.to_string()).document;
    let own_rows_from = document
        .as_ref()
        .and_then(|document| state.catalogues.own_rows_from(document));
    Ok(Json(json!({
        "version": row.version,
        "one_minute_only": document.as_ref().and_then(one_minute_reason),
        "reads_derivatives": document.as_ref().map(reads_derivatives),
        "own_rows_from": own_rows_from.map(|date| date.to_string()),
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
    Ok(Json(detailed(&state, id, ReadAs::Owner).await?))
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
