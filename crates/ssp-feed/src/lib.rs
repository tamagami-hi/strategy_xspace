pub mod check;
pub mod config;
pub mod db;
pub mod envelope;
pub mod format;
pub mod gate;
pub mod held;
pub mod http;
pub mod limits;
pub mod refresh;
pub mod routes;
pub mod routes_candles;
pub mod routes_chain;
pub mod routes_listings;
pub mod stall;
pub mod stream;
pub mod stream_channel;

use config::FeedConfig;
use gate::Gate;
use http::FeedState;
use limits::{Limits, TARGETS};
use ssp_core::feed::Feed;
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::registry::table::Registry;
use ssp_core::store::day_source::StoreAccess;
use stall::StallLimit;
use std::future::Future;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, RwLock};
use stream_channel::{STREAM_TARGETS, Streams};
use tokio::net::TcpListener;

const STORE_READ_BYTES: usize = 64 << 20;

fn registry_at(data: &Path) -> anyhow::Result<Registry> {
    match std::fs::read(data.join("registry").join(LOG_FILE)) {
        Ok(bytes) => Ok(read_log(&bytes).registry),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Registry::default()),
        Err(error) => Err(error.into()),
    }
}

pub fn feed_of(config: &FeedConfig) -> anyhow::Result<Option<Arc<Feed>>> {
    let Some(archive) = &config.archive else {
        return Ok(None);
    };
    let registry = match &config.data {
        Some(data) => registry_at(data)?,
        None => Registry::default(),
    };
    Ok(Some(Arc::new(Feed {
        archive: archive.clone(),
        store: config.cache.as_ref().map(|cache| StoreAccess {
            cache: cache.clone(),
            limit: STORE_READ_BYTES,
            allow_untrusted: true,
        }),
        registry: Arc::new(registry),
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
    };
    let streams = Arc::clone(&state.streams);
    let refreshing = tokio::spawn(refresh::keep_fresh(state.clone(), config.clone()));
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
