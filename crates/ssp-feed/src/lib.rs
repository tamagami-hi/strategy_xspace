#[path = "../../ssp-app/src/http/chain_expiries.rs"]
pub mod chain_expiries;
pub mod check;
pub mod config;
pub mod db;
pub mod envelope;
pub mod format;
pub mod gate;
pub mod held;
pub mod http;
pub mod limits;
pub mod minute_sources;
pub mod refresh;
pub mod routes;
pub mod routes_candles;
pub mod routes_chain;
pub mod routes_days;
pub mod routes_indices;
pub mod routes_listings;
pub mod routes_underlyings;
pub mod stall;
#[path = "../../ssp-app/src/http/stock_lists.rs"]
pub mod stock_lists;
pub mod stream;
pub mod stream_channel;

use config::FeedConfig;
use gate::Gate;
use http::FeedState;
use limits::{Limits, TARGETS};
use ssp_core::feed::Feed;
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::store::day_source::StoreAccess;
use stall::StallLimit;
use std::future::Future;
use std::sync::{Arc, RwLock};
use stream_channel::{STREAM_TARGETS, Streams};
use tokio::net::TcpListener;

const STORE_READ_BYTES: usize = 64 << 20;

pub fn feed_of(config: &FeedConfig) -> anyhow::Result<Option<Arc<Feed>>> {
    let Some(archive) = &config.archive else {
        return Ok(None);
    };
    Ok(Some(Arc::new(Feed {
        archive: archive.clone(),
        store: config.cache.as_ref().map(|cache| StoreAccess {
            cache: cache.clone(),
            limit: STORE_READ_BYTES,
            allow_untrusted: true,
        }),
    })))
}

pub async fn run(
    config: FeedConfig,
    listener: TcpListener,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    if !config.is_complete() {
        tracing::warn!(
            missing = %config.missing.join(", "),
            "feed configuration incomplete"
        );
    }
    tracing::info!("serving the market data API on {}", listener.local_addr()?);
    let state = FeedState {
        configured: config.is_complete(),
        gate: Arc::new(Gate::from_mode(&config.access)?),
        limits: Arc::new(Limits::new(TARGETS)),
        feed: Arc::new(RwLock::new(feed_of(&config)?)),
        tables: Arc::default(),
        listing: Arc::default(),
        streams: Streams::new(STREAM_TARGETS),
        pool: refresh::pool_of(&config),
        candles: config
            .candles
            .clone()
            .map(|root| Arc::new(CandleFiles { root })),
        lists: Arc::default(),
    };
    let streams = Arc::clone(&state.streams);
    let refreshing = tokio::spawn(refresh::keep_fresh(state.clone(), config));
    let bounded = StallLimit {
        listener,
        stall: state.limits.write_stall(),
    };
    let served = axum::serve(bounded, http::router(state))
        .with_graceful_shutdown(async move {
            shutdown.await;
            streams.close();
        })
        .await;
    refreshing.abort();
    Ok(served?)
}
