use crate::admin::rates::{date_of, refused};
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::minutes::listed_minutes;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::candles::calendar::StockDerivativeDays;
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::sources::{StockMinutes, stock_minutes, with_minutes, with_stock_minutes};
use std::sync::Arc;

#[derive(Debug, Default, Deserialize)]
pub struct UnderlyingsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub include_untrusted_days: Option<bool>,
}

pub async fn underlyings(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<UnderlyingsQuery>,
) -> Result<Json<Value>, ApiError> {
    let mut problems = Vec::new();
    let from = asked
        .from
        .as_deref()
        .and_then(|text| date_of("from", text, &mut problems));
    let to = asked
        .to
        .as_deref()
        .and_then(|text| date_of("to", text, &mut problems));
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        problems.push(detail("from", "after to"));
    }
    if !problems.is_empty() {
        return Err(refused(problems));
    }
    let query = Query {
        from,
        to,
        include_untrusted_days: asked.include_untrusted_days.unwrap_or(false),
    };
    let mut catalogue = state.catalogues.answer(&query).ok_or_else(|| {
        ApiError::unconfigured("the catalogue is not built: SSP_ARCHIVE_DIR is unset or unread")
    })?;
    with_minutes(&mut catalogue, &listed_minutes(&state, query).await?);
    let (stocks, unread) = listed_stock_minutes(&state, query).await?;
    with_stock_minutes(&mut catalogue, &stocks);
    let mut answer = serde_json::to_value(catalogue).map_err(ApiError::internal)?;
    if let Some(unread) = unread {
        answer["equity_days_unread"] = json!(unread);
    }
    Ok(Json(answer))
}

async fn listed_stock_minutes(
    state: &AppState,
    query: Query,
) -> Result<(Vec<StockMinutes>, Option<u64>), ApiError> {
    let Some(root) = state.candles_dir.clone() else {
        return Ok((Vec::new(), None));
    };
    state.stock_lists.fill(state.db.clone());
    let lists = Arc::clone(&state.stock_lists);
    let derivatives = state.catalogues.stock_derivatives().unwrap_or_default();
    let read = move || {
        let names = lists.read().listed_where(|date| query.holds(date));
        let none = StockDerivativeDays::default();
        let days_of = |name: &String| derivatives.get(name).unwrap_or(&none);
        let stocks = names
            .iter()
            .map(|name| stock_minutes(name, days_of(name), |date| query.holds(date)))
            .collect();
        (stocks, Some(lists.unread(&root)))
    };
    tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)
}
