use crate::db::admin_rows::read_admin_rows;
use crate::gate::Gate;
use crate::http::{FeedState, Tables, router};
use crate::limits::{LimitSettings, Limits, TARGETS};
use crate::refresh::listing_of;
use crate::routes_indices::list_indices;
use crate::stream_channel::{STREAM_TARGETS, Streams};
use axum::body::{Body, to_bytes};
use axum::http::Request;
use serde::Serialize;
use serde_json::Value;
use ssp_core::feed::Feed;
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::store::day_source::StoreAccess;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tower::ServiceExt;

const STORE_READ_BYTES: usize = 64 << 20;
const FLAGS: [&str; 5] = ["--archive", "--admin", "--requests", "--cache", "--candles"];
const NO_LIMIT: LimitSettings = LimitSettings {
    rate_per_second: 1e9,
    burst: 1e9,
    in_flight: 1,
    wait: Duration::from_secs(600),
    ..TARGETS
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckArgs {
    pub archive: PathBuf,
    pub admin: PathBuf,
    pub requests: PathBuf,
    pub cache: Option<PathBuf>,
    pub candles: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
struct Answered {
    path: String,
    status: u16,
    millis: f64,
    bytes: usize,
    source: Option<String>,
    error: Option<String>,
}

pub fn parse(args: &[String]) -> Result<CheckArgs, String> {
    let mut given: [Option<PathBuf>; FLAGS.len()] = Default::default();
    let mut words = args.iter();
    while let Some(flag) = words.next() {
        let at = FLAGS
            .iter()
            .position(|name| name == flag)
            .ok_or_else(|| format!("unknown flag: {flag}"))?;
        let value = words
            .next()
            .ok_or_else(|| format!("{flag} needs a value"))?;
        if given[at].replace(PathBuf::from(value)).is_some() {
            return Err(format!("{flag} is given twice"));
        }
    }
    let [archive, admin, requests, cache, candles] = given;
    let needed =
        |path: Option<PathBuf>, at: usize| path.ok_or_else(|| format!("check needs {}", FLAGS[at]));
    Ok(CheckArgs {
        archive: needed(archive, 0)?,
        admin: needed(admin, 1)?,
        requests: needed(requests, 2)?,
        cache,
        candles,
    })
}

fn state_of(args: &CheckArgs) -> Result<FeedState, String> {
    let failed = |error: &dyn std::fmt::Display| error.to_string();
    let rows = read_admin_rows(&args.admin).map_err(|error| failed(&error))?;
    let feed = Feed {
        archive: args.archive.clone(),
        store: args.cache.as_ref().map(|cache| StoreAccess {
            cache: cache.clone(),
            limit: STORE_READ_BYTES,
            allow_untrusted: true,
        }),
    };
    let tables = Tables {
        rates: rows.rates,
        sessions: rows.sessions,
        lot_sizes: rows.lot_sizes,
        charges: rows.charges,
        ..Tables::default()
    };
    let listing = listing_of(&args.archive, 0).map_err(|error| failed(&error))?;
    let state = FeedState {
        configured: true,
        gate: Arc::new(Gate::Development("check".to_string())),
        limits: Arc::new(Limits::new(NO_LIMIT)),
        feed: Arc::new(RwLock::new(Some(Arc::new(feed)))),
        tables: Arc::new(RwLock::new(Arc::new(tables))),
        listing: Arc::new(RwLock::new(Some(Arc::new(listing)))),
        streams: Streams::new(STREAM_TARGETS),
        pool: None,
        candles: args
            .candles
            .clone()
            .map(|root| Arc::new(CandleFiles { root })),
        lists: Arc::default(),
    };
    list_indices(&state);
    Ok(state)
}

async fn answered(state: &FeedState, path: &str) -> Result<Answered, String> {
    let request = Request::get(path)
        .body(Body::empty())
        .map_err(|error| error.to_string())?;
    let started = Instant::now();
    let response = router(state.clone())
        .oneshot(request)
        .await
        .map_err(|error| error.to_string())?;
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .map_err(|error| error.to_string())?;
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let text = |at: &str| body.pointer(at).and_then(Value::as_str).map(str::to_string);
    Ok(Answered {
        path: path.to_string(),
        status,
        millis: started.elapsed().as_secs_f64() * 1e3,
        bytes: bytes.len(),
        source: text("/meta/source"),
        error: text("/error/code"),
    })
}

pub async fn run_check(args: &CheckArgs, out: &mut impl Write) -> Result<(), String> {
    let state = state_of(args)?;
    let text = fs::read_to_string(&args.requests).map_err(|error| error.to_string())?;
    let mut report = Vec::new();
    for path in text.lines().filter(|line| !line.trim().is_empty()) {
        report.push(answered(&state, path.trim()).await?);
    }
    serde_json::to_writer_pretty(&mut *out, &report).map_err(|error| error.to_string())?;
    writeln!(out).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/check.rs"]
mod tests;
