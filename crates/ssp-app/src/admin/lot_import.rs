use crate::admin::costs::rebuild_catalogue;
use crate::admin::mktlots;
use crate::auth::login::actor_event;
use crate::auth::session::Admin;
use crate::db::audit;
use crate::db::cost_rows::NewLot;
use crate::db::lot_import::{ImportError, import_lots};
use crate::db::lot_refresh::lock;
use crate::db::settings;
use crate::http::AppState;
use crate::http::error::ApiError;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::StatusCode;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn unreadable(rejection: BytesRejection) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        let mut error = ApiError::bad_request("the CSV body exceeds 1 MiB");
        error.status = StatusCode::PAYLOAD_TOO_LARGE;
        error.code = "too_large";
        error
    } else {
        ApiError::bad_request("the CSV body could not be read")
    }
}

pub async fn import(
    State(state): State<AppState>,
    Admin(admin): Admin,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<Value>, ApiError> {
    let bytes = body.map_err(unreadable)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| ApiError::invalid("the CSV body must be UTF-8", Vec::new()))?;
    let parsed =
        mktlots::parse(text).map_err(|error| ApiError::invalid(error.to_string(), Vec::new()))?;
    let source = format!("NSE fo_mktlots.csv, imported by {}", admin.user.username);
    let mut transaction = state.pool()?.begin().await?;
    lock(&mut transaction).await?;
    let kinds: &[&str] = if settings::stock_option_rows_seeded(&mut *transaction).await? {
        &["stock_future", "stock_option"]
    } else {
        &["stock_future"]
    };
    let lots: Vec<NewLot<'_>> = parsed
        .lots
        .iter()
        .flat_map(|lot| {
            kinds.iter().map(|kind| NewLot {
                underlying: &lot.symbol,
                instrument_kind: kind,
                lot_size: lot.lot_size,
                first_expiry: lot.first_expiry,
                source: &source,
                note: &lot.month,
            })
        })
        .collect();
    let symbols = lots
        .iter()
        .map(|lot| lot.underlying)
        .collect::<BTreeSet<_>>()
        .len();
    let (inserted, unchanged) = import_lots(&mut transaction, &lots)
        .await
        .map_err(|error| match error {
            ImportError::Conflicts(details) => {
                let mut error = ApiError::conflict(
                    "the file's stock lots conflict with existing rows; no lot was imported",
                );
                error.details = details;
                error
            }
            ImportError::Database(error) => error.into(),
        })?;
    let response = json!({
        "symbols": symbols,
        "months": parsed.months,
        "inserted": inserted,
        "unchanged": unchanged,
        "index_rows_left": parsed.index_rows,
    });
    let mut event = actor_event(
        &admin.user,
        "lot_sizes_imported",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("lot_sizes");
    event.target_id = Some("fo_mktlots.csv".to_string());
    event.detail = Some(response.clone());
    audit::record(&mut transaction, &event, state.clock.now()).await?;
    transaction.commit().await?;
    rebuild_catalogue(&state).await;
    Ok(Json(response))
}
