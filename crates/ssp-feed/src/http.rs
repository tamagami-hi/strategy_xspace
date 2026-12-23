use crate::chain_expiries::ChainExpiries;
use crate::db::source_days::Mark;
use crate::envelope::{Failure, Pairs, RequestId};
use crate::format::Format;
use crate::gate::Gate;
use crate::held::held;
use crate::limits::Limits;
use crate::minute_sources::MinuteSources;
use crate::refresh::Listing;
use crate::stock_lists::StockLists;
use crate::stream::stream;
use crate::stream_channel::{Consumer, Streams};
use crate::{
    routes, routes_candles, routes_chain, routes_days, routes_indices, routes_listings,
    routes_underlyings,
};
use aws_lc_rs::digest::{SHA256, digest};
use axum::extract::{Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::archive::chain::header::ist_date;
use ssp_core::calendar::days::trading_dates;
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::feed::candle_indices::IndexRow;
use ssp_core::feed::time::parse_instant;
use ssp_core::feed::{Feed, FeedError};
use ssp_core::scan::Scanned;
use ssp_core::tables::{ChargeRow, LotSizeRow, RiskFreeRateRow, SessionRow};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Instant;
use time::{Date, OffsetDateTime};
use tower_http::CompressionLevel;
use tower_http::compression::CompressionLayer;

const FINISHED_DAY: &str = "private, max-age=86400";
const LISTING: &str = "private, max-age=60";
const NO_STORE: &str = "no-store";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tables {
    pub rates: Vec<RiskFreeRateRow>,
    pub sessions: Vec<SessionRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub charges: Vec<ChargeRow>,
    pub scanned: Arc<Scanned>,
    pub scan_mark: Option<Mark>,
}

#[derive(Clone)]
pub struct FeedState {
    pub configured: bool,
    pub gate: Arc<Gate>,
    pub limits: Arc<Limits>,
    pub feed: Arc<RwLock<Option<Arc<Feed>>>>,
    pub tables: Arc<RwLock<Arc<Tables>>>,
    pub listing: Arc<RwLock<Option<Arc<Listing>>>>,
    pub streams: Arc<Streams>,
    pub pool: Option<PgPool>,
    pub candles: Option<Arc<CandleFiles>>,
    pub lists: Arc<CandleLists>,
}

#[derive(Debug, Default)]
pub struct CandleLists {
    pub stocks: Arc<StockLists>,
    pub expiries: ChainExpiries,
    pub indices: RwLock<Option<Arc<Vec<IndexRow>>>>,
    pub minutes: RwLock<Option<Arc<MinuteSources>>>,
    pub listed_at: RwLock<Option<Mark>>,
}

impl CandleLists {
    pub(crate) fn listed_at(&self) -> Option<Mark> {
        *self
            .listed_at
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_listed_at(&self, mark: Option<Mark>) {
        *self
            .listed_at
            .write()
            .unwrap_or_else(PoisonError::into_inner) = mark;
    }
}

impl FeedState {
    pub(crate) fn tables(&self) -> Arc<Tables> {
        self.tables
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn listing(&self) -> Result<Arc<Listing>, FeedError> {
        self.listing
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| FeedError::Unconfigured("the catalogue is not built".to_string()))
    }

    pub(crate) fn feed(&self) -> Result<Arc<Feed>, FeedError> {
        self.feed
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| FeedError::Unconfigured("the feed is not configured".to_string()))
    }
}

pub fn router(state: FeedState) -> Router {
    let holding = middleware::from_fn_with_state(state.clone(), held);
    let finished = Router::new()
        .route("/seconds", get(routes::seconds))
        .route("/candles", get(routes_candles::candles))
        .route("/chain", get(routes_chain::chain))
        .route("/snapshot", get(routes::snapshot))
        .layer(holding.clone())
        .layer(middleware::from_fn(tagged));
    let listings = Router::new()
        .route("/days", get(routes_days::days))
        .route("/underlyings", get(routes_underlyings::underlyings))
        .route("/indices", get(routes_indices::indices))
        .route("/instruments", get(routes_listings::instruments))
        .layer(middleware::from_fn(listed))
        .layer(holding);
    let api = finished
        .merge(listings)
        .route("/stream", get(stream))
        .layer(middleware::from_fn_with_state(state.clone(), guarded));
    Router::new()
        .route("/health", get(health))
        .nest("/api/feed/v1", api)
        .layer(CompressionLayer::new().quality(CompressionLevel::Fastest))
        .with_state(state)
}

async fn health(State(state): State<FeedState>) -> Json<Value> {
    let status = if state.configured {
        "ok"
    } else {
        "unconfigured"
    };
    let candles = match state.candles.clone() {
        Some(files) => blocking(move || Ok(files.health()))
            .await
            .unwrap_or("unreadable"),
        None => "unconfigured",
    };
    let mut body = json!({
        "status": status,
        "version": env!("CARGO_PKG_VERSION"),
        "candles": candles,
    });
    if let Ok(listing) = state.listing() {
        body["archive_days"] = json!(trading_dates(&listing.days).len());
    }
    if let Ok(feed) = state.feed()
        && let Ok(Some(days)) = blocking(move || Ok(feed.stored_days())).await
    {
        body["store_days"] = json!(days);
    }
    Json(body)
}

async fn guarded(State(state): State<FeedState>, mut request: Request, next: Next) -> Response {
    let id = RequestId::fresh();
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let Some(name) = state.gate.common_name(request.headers(), now).await else {
        return Failure::access_required(&id).into_response();
    };
    tracing::info!(common_name = %name, path = %request.uri().path(), "feed request");
    if !state.limits.admit(&name, Instant::now()) {
        return Failure::rate_limited(&id).into_response();
    }
    request.extensions_mut().insert(id);
    request.extensions_mut().insert(Consumer(name));
    next.run(request).await
}

fn tag_of(request: &Request) -> String {
    let chosen = Format::of(None, request.headers());
    let asked = format!("{} {chosen:?}", request.uri());
    let hash: String = digest(&SHA256, asked.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("W/\"{hash}\"")
}

fn opaque(tag: &str) -> &str {
    let tag = tag.trim();
    tag.strip_prefix("W/").unwrap_or(tag)
}

fn weakly_matches(given: &HeaderValue, tag: &str) -> bool {
    given
        .to_str()
        .is_ok_and(|given| given.split(',').any(|one| opaque(one) == opaque(tag)))
}

fn reads_files(request: &Request) -> bool {
    let source = Query::<Pairs>::try_from_uri(request.uri())
        .ok()
        .and_then(|query| {
            let named = query.0.into_iter().find(|(name, _)| name == "source");
            named.map(|(_, value)| value)
        });
    match request.uri().path() {
        "/candles" => source.as_deref().is_none_or(|source| source == "candles"),
        "/chain" => source.as_deref() == Some("candles"),
        _ => false,
    }
}

async fn tagged(request: Request, next: Next) -> Response {
    if reads_files(&request) {
        let mut response = next.run(request).await;
        if response.status().is_success() {
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
        }
        return response;
    }
    let tag = tag_of(&request);
    let matched = request
        .headers()
        .get(header::IF_NONE_MATCH)
        .is_some_and(|given| weakly_matches(given, &tag));
    let mut response = if matched {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        next.run(request).await
    };
    if matched || response.status().is_success() {
        let headers = response.headers_mut();
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(FINISHED_DAY),
        );
        headers.insert(
            header::VARY,
            HeaderValue::from_static("accept, accept-encoding"),
        );
        if let Ok(value) = HeaderValue::from_str(&tag) {
            headers.insert(header::ETAG, value);
        }
    }
    response
}

async fn listed(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    if response.status().is_success() {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static(LISTING));
    }
    response
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, FeedError> + Send + 'static,
) -> Result<T, FeedError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| FeedError::Internal(error.to_string()))?
}

pub(crate) fn date_of(text: &str) -> Result<Date, FeedError> {
    let instant = parse_instant(text)?;
    ist_date(instant).ok_or_else(|| FeedError::BadTime(format!("{text} is out of range")))
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/http.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/feed/compressed.rs"]
mod compressed;
