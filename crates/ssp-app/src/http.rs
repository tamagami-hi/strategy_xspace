pub mod adjustments;
pub mod analyses;
pub mod analysis_delete;
pub mod analysis_list;
mod analysis_subject;
pub mod arrow;
pub mod breakdown;
mod cancelled;
mod candle_bars;
pub mod candle_days;
pub mod chain_expiries;
mod coarse_days;
pub mod compare;
pub mod copies;
mod dashboard;
pub mod directory;
pub mod equity;
pub mod error;
pub mod extract;
mod fill_candles;
pub mod filters;
pub mod given;
mod health;
pub mod holdouts;
pub mod jobs;
mod kept_expiries;
mod left_out;
pub mod limits;
mod live;
pub mod market;
pub mod market_data;
pub mod market_series;
mod minutes;
pub mod notices;
mod positions;
mod removal;
pub mod replays;
pub mod results;
mod routes;
pub mod rows;
mod run_days;
pub mod run_delete;
mod run_files;
pub mod run_ohlc;
pub mod run_pair;
pub mod run_setup;
pub mod runs;
mod runs_from;
pub mod shares;
pub mod slippage;
mod stand_ins;
mod stock_days;
pub mod stock_lists;
pub mod strategies;
pub mod strategy_delete;
pub mod sweep_delete;
pub mod sweep_trials;
pub mod sweeps;
pub mod unknowns;
mod view_metrics;
pub mod walk_forward;
pub mod what_if;
pub mod whole_trades;

use crate::admin::undated_rates::UndatedRates;
use crate::auth::gate::{AccessGate, require_access};
use crate::auth::mcp::{McpGate, require_mcp_client};
use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::http::error::ApiError;
use crate::jobs::lot_rises::LotRises;
use crate::live::desk::Live;
use crate::mcp;
use crate::replay::Replays;
use crate::replay::live::boards::Boards;
use crate::replay::whatif::installed::WhatIf;
use axum::extract::DefaultBodyLimit;
use axum::routing::{any, get};
use axum::{Router, middleware};
pub(crate) use routes::routes;
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower_http::compression::CompressionLayer;

pub const BODY_LIMIT: usize = 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pub configured: bool,
    pub db: Option<PgPool>,
    pub gate: Arc<AccessGate>,
    pub mcp_gate: Arc<McpGate>,
    pub clock: Arc<dyn Clock>,
    pub session_days: i64,
    pub catalogues: Arc<Catalogues>,
    pub sources: Option<Sources>,
    pub app_data: Option<PathBuf>,
    pub lot_refresh_configured: bool,
    pub span_dir: Option<PathBuf>,
    pub rates_dir: Option<PathBuf>,
    pub candles_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub replays: Arc<Replays>,
    pub limits: Arc<limits::Limits>,
    pub stock_lists: Arc<stock_lists::StockLists>,
    pub chain_expiries: Arc<chain_expiries::ChainExpiries>,
    pub lot_rises: Arc<LotRises>,
    pub undated_rates: Arc<UndatedRates>,
    pub what_if: WhatIf,
    pub live: Arc<Live>,
    pub boards: Arc<Boards>,
}

impl AppState {
    pub fn pool(&self) -> Result<&PgPool, ApiError> {
        self.db
            .as_ref()
            .ok_or_else(|| ApiError::unconfigured("the database is not configured"))
    }
}

pub fn router(state: AppState, ui_dir: &Path) -> Router {
    let api = routes()
        .route("/api/{*rest}", any(|| async { ApiError::not_found() }))
        .fallback_service(dashboard::dashboard(ui_dir))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            limits::requests,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_access,
        ));
    let mcp = Router::new()
        .route_service("/api/mcp", mcp::service(state.clone(), Arc::default()))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_mcp_client,
        ));
    Router::new()
        .route("/health", get(health::health))
        .merge(mcp)
        .merge(api)
        .layer(CompressionLayer::new())
        .with_state(state)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/http.rs"]
mod tests;
