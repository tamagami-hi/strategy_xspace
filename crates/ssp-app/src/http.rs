pub mod adjustments;
pub mod analyses;
pub mod analysis_delete;
pub mod analysis_list;
mod analysis_subject;
pub mod arrow;
pub mod breakdown;
mod cancelled;
pub mod candle_days;
pub mod chain_expiries;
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
pub mod limits;
pub mod market;
pub mod market_data;
pub mod market_series;
mod minutes;
pub mod notices;
mod positions;
mod removal;
pub mod replays;
pub mod results;
pub mod rows;
mod run_days;
pub mod run_delete;
mod run_files;
pub mod run_ohlc;
pub mod run_pair;
pub mod run_setup;
pub mod runs;
pub mod shares;
pub mod slippage;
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

use crate::admin;
use crate::admin::{charges, days, freezes, lots, plans, rates, sessions, special_sessions};
use crate::auth::gate::{AccessGate, require_access};
use crate::auth::login;
use crate::catalogue::{Catalogues, Sources};
use crate::clock::Clock;
use crate::http::error::ApiError;
use crate::replay::Replays;
use axum::extract::DefaultBodyLimit;
use axum::routing::{any, delete, get, patch, post, put};
use axum::{Router, middleware};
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
}

impl AppState {
    pub fn pool(&self) -> Result<&PgPool, ApiError> {
        self.db
            .as_ref()
            .ok_or_else(|| ApiError::unconfigured("the database is not configured"))
    }
}

pub fn router(state: AppState, ui_dir: &Path) -> Router {
    let api = Router::new()
        .route("/api/v1/auth/identity", get(login::identity))
        .route("/api/v1/auth/login", post(login::login))
        .route("/api/v1/auth/logout", post(login::logout))
        .route("/api/v1/auth/me", get(login::me))
        .route("/api/v1/auth/change-password", post(login::change_password))
        .route(
            "/api/v1/admin/users",
            get(admin::users::list).post(admin::users::create),
        )
        .route("/api/v1/admin/users/{id}", patch(admin::users::change))
        .route(
            "/api/v1/admin/users/{id}/reset-password",
            post(admin::users::reset_password),
        )
        .route("/api/v1/admin/usage", get(admin::jobs::usage))
        .route("/api/v1/admin/jobs", get(admin::jobs::list))
        .route("/api/v1/admin/jobs/{id}/cancel", post(admin::jobs::cancel))
        .route("/api/v1/admin/audit", get(admin::audit::list))
        .route(
            "/api/v1/admin/market-events",
            get(admin::events::list).post(admin::events::add),
        )
        .route(
            "/api/v1/admin/market-events/{id}",
            delete(admin::events::remove),
        )
        .route(
            "/api/v1/admin/market-event-spans",
            get(admin::event_spans::list).post(admin::event_spans::add),
        )
        .route(
            "/api/v1/admin/market-event-spans/{id}",
            delete(admin::event_spans::remove),
        )
        .route("/api/v1/admin/market", get(admin::market::overview))
        .route(
            "/api/v1/admin/market/market-scan",
            post(admin::market::market_scan),
        )
        .route(
            "/api/v1/admin/market/lot-refresh",
            post(admin::market::lot_refresh),
        )
        .route("/api/v1/admin/lot-days", get(admin::lot_days::coverage))
        .route(
            "/api/v1/admin/lot-days/downloads",
            get(admin::lot_days::downloads),
        )
        .route("/api/v1/admin/lot-days/{date}", get(admin::lot_days::day))
        .route("/api/v1/admin/storage", get(admin::storage::overview))
        .route(
            "/api/v1/admin/storage/budget",
            axum::routing::put(admin::storage::set_budget),
        )
        .route(
            "/api/v1/admin/store/transcode",
            post(admin::storage::transcode),
        )
        .route("/api/v1/admin/store/evict", post(admin::storage::evict))
        .route("/api/v1/admin/settings", get(admin::settings::list))
        .route(
            "/api/v1/admin/settings/{key}",
            axum::routing::put(admin::settings::change),
        )
        .route("/api/v1/runs", get(runs::list).post(runs::create))
        .route(
            "/api/v1/runs/{id}",
            get(runs::read).delete(run_delete::delete),
        )
        .route("/api/v1/runs/{id}/cancel", post(runs::cancel))
        .route("/api/v1/runs/{id}/metrics", get(results::metrics))
        .route("/api/v1/runs/{id}/daily", get(results::daily))
        .route("/api/v1/runs/{id}/trades", get(results::trades))
        .route("/api/v1/runs/{id}/fills", get(results::fills))
        .route("/api/v1/runs/{id}/equity", get(equity::equity))
        .route("/api/v1/runs/{id}/events", get(results::events))
        .route("/api/v1/runs/{id}/breakdown", get(breakdown::breakdown))
        .route("/api/v1/runs/{id}/slippage", get(slippage::slippage))
        .route("/api/v1/runs/compare", post(compare::compare))
        .route("/api/v1/runs/pair", post(run_pair::create))
        .route("/api/v1/brokerage-plans", get(plans::choices))
        .route(
            "/api/v1/strategies/{id}/holdout",
            get(holdouts::read).post(holdouts::lock),
        )
        .route("/api/v1/holdouts/{id}/spend", post(holdouts::spend))
        .route("/api/v1/sweeps", post(sweeps::create).get(sweeps::list))
        .route(
            "/api/v1/sweeps/{id}",
            get(sweeps::read).delete(sweep_delete::delete),
        )
        .route("/api/v1/sweeps/walk-forward", post(walk_forward::create))
        .route("/api/v1/sweeps/{id}/cancel", post(sweeps::cancel))
        .route("/api/v1/sweeps/{id}/trials", get(sweep_trials::trials))
        .route("/api/v1/sweeps/{id}/surface", get(sweep_trials::surface))
        .route(
            "/api/v1/analyses",
            post(analyses::create).get(analysis_list::list),
        )
        .route(
            "/api/v1/analyses/{id}",
            get(analyses::read).delete(analysis_delete::delete),
        )
        .route("/api/v1/analyses/{id}/report", get(analyses::report))
        .route(
            "/api/v1/analyses/{id}/figures/{name}",
            get(analyses::figure),
        )
        .route("/api/v1/analyses/{id}/tables/{name}", get(analyses::table))
        .route(
            "/api/v1/runs/{id}/adjustments",
            get(adjustments::list).post(adjustments::apply),
        )
        .route(
            "/api/v1/runs/{id}/shares",
            get(shares::list).post(shares::create),
        )
        .route(
            "/api/v1/runs/{id}/shares/{user_id}",
            delete(shares::withdraw),
        )
        .route("/api/v1/shared", get(shares::shared_with_me))
        .route("/api/v1/shares/given", get(given::list))
        .route("/api/v1/users/directory", get(directory::list))
        .route("/api/v1/notifications", get(notices::list))
        .route("/api/v1/notifications/{id}/read", post(notices::read))
        .route("/api/v1/notifications/read_all", post(notices::read_all))
        .route("/api/v1/admin/shares", get(admin::shares::list))
        .route(
            "/api/v1/admin/shares/{id}/{user_id}",
            delete(admin::shares::stop),
        )
        .route("/api/v1/replays", post(replays::open))
        .route(
            "/api/v1/replays/{id}",
            get(replays::read).delete(replays::close),
        )
        .route("/api/v1/replays/{id}/control", post(replays::control))
        .route("/api/v1/replays/{id}/stream", get(replays::stream))
        .route("/api/v1/replays/{id}/chain", get(replays::chain))
        .route("/api/v1/replays/{id}/series", get(replays::series))
        .route("/api/v1/replays/{id}/margin", get(replays::margin))
        .route("/api/v1/replays/{id}/payoff", get(replays::payoff))
        .route("/api/v1/replays/{id}/orders", post(replays::place_order))
        .route("/api/v1/replays/{id}/legs/{leg}", delete(replays::undo_leg))
        .route(
            "/api/v1/replays/{id}/legs/{leg}/risk",
            put(replays::set_leg_rules).delete(replays::clear_leg_rules),
        )
        .route(
            "/api/v1/replays/{id}/book",
            get(replays::read_book).post(replays::import_book),
        )
        .route(
            "/api/v1/replays/{id}/book/charges",
            put(replays::book_charges),
        )
        .route(
            "/api/v1/replays/{id}/alerts",
            get(replays::list_alerts).post(replays::add_alert),
        )
        .route(
            "/api/v1/replays/{id}/alerts/{alert}",
            put(replays::edit_alert).delete(replays::remove_alert),
        )
        .route(
            "/api/v1/admin/risk-free-rates",
            get(rates::list_rates).post(rates::enter_rate),
        )
        .route(
            "/api/v1/admin/risk-free-rates/{id}",
            patch(rates::correct_rate),
        )
        .route(
            "/api/v1/admin/risk-free-rates/{id}/verify",
            post(admin::rate_import::verify),
        )
        .route(
            "/api/v1/admin/rates/import",
            get(admin::rate_import::status).post(admin::rate_import::import_now),
        )
        .route(
            "/api/v1/admin/holidays",
            get(days::holidays).post(days::enter_holiday),
        )
        .route("/api/v1/admin/holidays/{id}", delete(days::remove_holiday))
        .route(
            "/api/v1/admin/weekend-sessions",
            get(days::weekend).post(days::enter_weekend),
        )
        .route(
            "/api/v1/admin/weekend-sessions/{id}",
            delete(days::remove_weekend),
        )
        .route(
            "/api/v1/admin/special-sessions",
            get(special_sessions::list).post(special_sessions::add),
        )
        .route(
            "/api/v1/admin/special-sessions/{id}",
            delete(special_sessions::remove),
        )
        .route(
            "/api/v1/admin/brokerage-plans",
            get(plans::list).post(plans::add),
        )
        .route("/api/v1/admin/brokerage-plans/{id}", patch(plans::change))
        .route("/api/v1/admin/lot-sizes", get(lots::list).post(lots::add))
        .route(
            "/api/v1/admin/lot-sizes/import",
            post(admin::lot_import::import),
        )
        .route("/api/v1/admin/lot-sizes/{id}", patch(lots::change_row))
        .route("/api/v1/admin/lot-sizes/{id}/verify", post(lots::verify))
        .route(
            "/api/v1/admin/charges",
            get(charges::list).post(charges::add),
        )
        .route("/api/v1/admin/charges/{id}", patch(charges::change_row))
        .route("/api/v1/admin/charges/{id}/verify", post(charges::verify))
        .route(
            "/api/v1/admin/sessions",
            get(sessions::list).post(sessions::add),
        )
        .route("/api/v1/admin/sessions/{id}", patch(sessions::change_row))
        .route("/api/v1/admin/sessions/{id}/verify", post(sessions::verify))
        .route(
            "/api/v1/admin/brokerage-plans/{id}/verify",
            post(plans::verify),
        )
        .route(
            "/api/v1/admin/freeze-quantities",
            get(freezes::list).post(freezes::add),
        )
        .route(
            "/api/v1/admin/freeze-quantities/{id}",
            patch(freezes::change_row),
        )
        .route(
            "/api/v1/admin/freeze-quantities/{id}/verify",
            post(freezes::verify),
        )
        .route(
            "/api/v1/strategies",
            get(strategies::list).post(strategies::create),
        )
        .route("/api/v1/strategies/validate", post(strategies::check))
        .route(
            "/api/v1/strategies/schema",
            get(strategies::document_schema),
        )
        .route(
            "/api/v1/strategies/{id}",
            get(strategies::read)
                .patch(strategies::change)
                .delete(strategy_delete::delete),
        )
        .route("/api/v1/strategies/{id}/copy", post(copies::create))
        .route(
            "/api/v1/strategies/{id}/versions",
            post(strategies::add_version),
        )
        .route(
            "/api/v1/strategies/{id}/versions/{version}",
            get(strategies::read_version),
        )
        .route("/api/v1/market/status", get(jobs::market_status))
        .route("/api/v1/market/underlyings", get(market::underlyings))
        .route("/api/v1/market/days", get(market_data::days))
        .route("/api/v1/market/candle-days", get(candle_days::days))
        .route("/api/v1/market/chain", get(market_series::chain))
        .route("/api/v1/market/series", get(market_series::series))
        .route("/api/v1/market/bars", get(market_series::bars))
        .route("/api/v1/market/instruments", get(market_data::instruments))
        .route("/api/v1/jobs", get(jobs::list))
        .route("/api/v1/jobs/stream", get(jobs::stream))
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
    Router::new()
        .route("/health", get(health::health))
        .merge(api)
        .layer(CompressionLayer::new())
        .with_state(state)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/http.rs"]
mod tests;
