use crate::admin::costs::{self, change, conflict, rebuild_catalogue, record, source_of};
use crate::admin::percent;
use crate::admin::rates::{date_of, ppb_of, refused};
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::Admin;
use crate::db::cost_rows::{self, ChargeRateRow, CostTable, NewCharge};
use crate::db::tables::GST_ON_BROKERAGE;
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::exchange::Exchange;
use ssp_core::tables::{ChargeBasis, ChargeComponent, ChargeSide};

pub const CHARGE_KINDS: [&str; 6] = [
    "index_option",
    "index_future",
    "stock_future",
    "stock_option",
    "equity_intraday",
    "equity_delivery",
];
const KIND: &str = "charge_rate";

#[derive(Debug, Deserialize)]
pub struct ChargeFields {
    pub exchange: String,
    pub instrument_kind: String,
    pub component: String,
    pub side: String,
    pub basis: String,
    pub rate_pct: String,
    pub applies_to: Option<Vec<String>>,
    pub effective_from: String,
    pub note: Option<String>,
}

pub fn view(row: &ChargeRateRow) -> Value {
    json!({
        "id": row.id,
        "exchange": row.exchange,
        "instrument_kind": row.instrument_kind,
        "component": row.component,
        "side": row.side,
        "basis": row.basis,
        "rate_ppb": row.rate_ppb,
        "rate_pct": percent::text(row.rate_ppb),
        "applies_to": row.applies_to,
        "effective_from": row.effective_from.to_string(),
        "source": row.source,
        "verified": row.verified,
        "verified_ts": row.verified_at.map(unix_ms),
        "note": row.note,
    })
}

fn named<'a>(
    field: &str,
    text: &'a str,
    known: bool,
    expected: &str,
    problems: &mut Vec<Detail>,
) -> &'a str {
    if !known {
        problems.push(detail(field, expected));
    }
    text
}

fn applies_to(names: Option<&[String]>, problems: &mut Vec<Detail>) -> Option<Vec<String>> {
    let names: Vec<String> = names?.iter().map(|name| name.trim().to_string()).collect();
    let known =
        |name: &String| name == GST_ON_BROKERAGE || ChargeComponent::from_name(name).is_some();
    if !names.iter().all(known) {
        problems.push(detail(
            "applies_to",
            "charge components, or brokerage, that a charge is levied on",
        ));
    }
    (!names.is_empty()).then_some(names)
}

fn checked<'a>(fields: &'a ChargeFields, source: &'a str) -> Result<NewCharge<'a>, ApiError> {
    let mut problems = Vec::new();
    let exchange = fields.exchange.trim();
    let known = Exchange::from_name(exchange).is_some();
    let exchange = named("exchange", exchange, known, "NSE or BSE", &mut problems);
    let kind = fields.instrument_kind.trim();
    let known = CHARGE_KINDS.contains(&kind);
    let expected = "index_option, index_future, stock_future, stock_option, equity_intraday or equity_delivery";
    let kind = named("instrument_kind", kind, known, expected, &mut problems);
    let component = fields.component.trim();
    let known = ChargeComponent::from_name(component).is_some();
    let component = named(
        "component",
        component,
        known,
        "a charge component",
        &mut problems,
    );
    let side = fields.side.trim();
    let known = ChargeSide::from_name(side).is_some();
    let side = named("side", side, known, "buy, sell or both", &mut problems);
    let basis = fields.basis.trim();
    let known = ChargeBasis::from_name(basis).is_some();
    let expected = "premium_turnover, turnover, settlement_value or charges";
    let basis = named("basis", basis, known, expected, &mut problems);
    let rate_ppb = ppb_of("rate_pct", &fields.rate_pct, &mut problems);
    let applies_to = applies_to(fields.applies_to.as_deref(), &mut problems);
    let effective_from = date_of("effective_from", &fields.effective_from, &mut problems);
    match (rate_ppb, effective_from) {
        (Some(rate_ppb), Some(effective_from)) if problems.is_empty() => Ok(NewCharge {
            exchange,
            instrument_kind: kind,
            component,
            side,
            basis,
            rate_ppb,
            applies_to,
            effective_from,
            source,
            note: fields.note.as_deref().map_or("", str::trim),
        }),
        _ => Err(refused(problems)),
    }
}

fn key(charge: &NewCharge<'_>) -> String {
    format!(
        "{} {} {} on {} from {}",
        charge.exchange,
        charge.instrument_kind,
        charge.component,
        charge.side,
        charge.effective_from
    )
}

pub async fn list(State(state): State<AppState>, _: Admin) -> Result<Json<Value>, ApiError> {
    let rows = cost_rows::charges(state.pool()?).await?;
    let items: Vec<Value> = rows.iter().map(view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<ChargeFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let source = source_of(&admin);
    let charge = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let id = cost_rows::insert_charge(&mut transaction, &charge)
        .await
        .map_err(|error| conflict(error, || key(&charge)))?;
    let row = cost_rows::charge(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let entered = view(&row);
    let action = "charge_rate_entered";
    record(
        &mut transaction,
        &state,
        &admin,
        action,
        (KIND, id),
        Some(entered.clone()),
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok((StatusCode::CREATED, Json(entered)))
}

pub async fn change_row(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
    Body(fields): Body<ChargeFields>,
) -> Result<Json<Value>, ApiError> {
    let source = source_of(&admin);
    let charge = checked(&fields, &source)?;
    let mut transaction = state.pool()?.begin().await?;
    let was = cost_rows::charge(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    cost_rows::change_charge(&mut transaction, id, &charge)
        .await
        .map_err(|error| conflict(error, || key(&charge)))?;
    let row = cost_rows::charge(&mut transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = view(&row);
    let changed = change(view(&was), &now);
    record(
        &mut transaction,
        &state,
        &admin,
        "charge_rate_changed",
        (KIND, id),
        changed,
    )
    .await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(now))
}

pub async fn verify(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<i64>,
) -> Result<Json<Value>, ApiError> {
    costs::verify(&state, &admin, CostTable::ChargeRates, KIND, id).await?;
    let mut connection = state.pool()?.acquire().await?;
    let row = cost_rows::charge(&mut connection, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}
