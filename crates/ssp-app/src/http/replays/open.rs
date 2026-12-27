use super::candle_open::{candles_asked, open_candles};
use super::live_open::{is_live, open_live};
use super::run_day::as_the_run_s_day;
use super::{day_refused, refused};
use crate::auth::session::SignedIn;
use crate::db::{settings, stock_splits, tables};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::http::replays::scanned::{chain_scanned, scan_holding};
use crate::jobs::transcode::{LIMIT_BYTES, parse_date};
use crate::replay::alert_market::OptionPricing;
use crate::replay::attach::{
    AttachBody, Opening, archived_dates, attached_of, columns_of, named_vix_of, prior_of, trusted,
    vix_of, warm_of, with_past,
};
use crate::replay::attach_candles::seconds_only;
use crate::replay::attach_stock::{StockOpening, stock_day_with};
use crate::replay::attached::Attached;
use crate::replay::day::{Priced, ReplayDay, Watched};
use crate::replay::futures::{Asked, FutureTape, Futures, candle_tape, futures_of};
use crate::replay::manual::ManualRows;
use crate::replay::step_day::Warm;
use crate::replay::stock::STOCKS;
use crate::replay::stood_in::{attached_with_stand_ins, manual_with_stand_ins};
use crate::replay::{NewSession, open_day};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{INDICES, MatrixKind, Underlying, matrix_day_files};
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use std::sync::Arc;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewReplay {
    pub date: String,
    pub underlying: String,
    pub source: Option<String>,
    pub strategy: Option<AttachBody>,
    #[serde(default)]
    pub run_id: Option<Uuid>,
}

const PRICE_AND_VOLUME: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];

type DayOpened = (Option<DayColumns>, Option<Attached>);

fn day_with(opening: &Opening<'_>, attached: Option<Attached>) -> Result<DayOpened, ApiError> {
    if attached.is_some() {
        trusted(opening)?;
    }
    let columns = attached.as_ref().map_or_else(
        || PRICE_AND_VOLUME.to_vec(),
        |attached| columns_of(&attached.document),
    );
    let (sources, cache) = (opening.sources, opening.cache.clone());
    let day = open_day(sources, cache, opening.underlying, opening.date, columns);
    let day = day.map_err(|error| day_refused(&error))?;
    let day = day.filter(|day| !day.is_empty());
    let Some(mut attached) = attached else {
        return Ok((day, None));
    };
    attached.archived_dates = archived_dates(opening)?;
    let past = prior_of(opening, &attached)?;
    let mut attached = with_past(attached, past);
    attached.vix = vix_of(opening, &attached.document)?;
    attached.named_vix = named_vix_of(opening, &attached.document)?;
    attached.warm = warm_of(opening, &attached)?.map(Warm::Chain);
    Ok((day, Some(attached)))
}

pub(super) async fn most_replays(state: &AppState) -> Result<usize, ApiError> {
    let rows = settings::snapshot(state.pool()?).await?;
    let row = rows.iter().find(|row| row.key == settings::MAX_REPLAYS);
    let most = row.and_then(|row| row.value.0.as_u64());
    let most = most.filter(|most| *most >= 1);
    let most = most.ok_or_else(|| ApiError::unconfigured("max_replays_per_user is not set"))?;
    Ok(most as usize)
}

pub(super) type Watching = (Watched, ReplayDay, Option<Attached>);

async fn index_day(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    underlying: Underlying,
    date: Date,
) -> Result<Watching, ApiError> {
    let sources = state.sources.clone().ok_or_else(unconfigured)?;
    let attached = match &body.strategy {
        Some(asked) => {
            let (watched, walked) = (Watched::Index(underlying), seconds_only(asked)?);
            Some(attached_of(state, signed, asked, (&watched, &walked), date).await?)
        }
        None => None,
    };
    if !chain_scanned(state, underlying, date).await? {
        return Err(ApiError::not_found());
    }
    let cache = state.cache_dir.clone();
    let opened = tokio::task::spawn_blocking(move || {
        let opening = Opening {
            sources: &sources,
            cache,
            underlying,
            date,
        };
        day_with(&opening, attached)
    });
    let (day, attached) = opened.await.map_err(ApiError::internal)??;
    let day = day.ok_or_else(ApiError::not_found)?;
    Ok((
        Watched::Index(underlying),
        ReplayDay::Chain(Arc::new(day)),
        attached,
    ))
}

async fn stock_day(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    date: Date,
) -> Result<Watching, ApiError> {
    let sources = state.sources.clone().ok_or_else(unconfigured)?;
    let watched = Watched::Stock(body.underlying.clone());
    let attached = match &body.strategy {
        Some(asked) => {
            let walked = seconds_only(asked)?;
            Some(attached_of(state, signed, asked, (&watched, &walked), date).await?)
        }
        None => None,
    };
    let listed = matrix_day_files(&sources.archive, MatrixKind::Stocks, date);
    if !matches!(listed, Ok(Some(_))) {
        return Err(ApiError::not_found());
    }
    let stocks = MatrixKind::Stocks.folder();
    scan_holding(state, &body.underlying, date, stocks).await?;
    let store = state.cache_dir.clone().map(|cache| (cache, LIMIT_BYTES));
    let cache = state.cache_dir.clone();
    let symbol = body.underlying.clone();
    let opened = tokio::task::spawn_blocking(move || {
        let opening = StockOpening {
            sources: &sources,
            store,
            cache,
            symbol: &symbol,
            date,
        };
        stock_day_with(&opening, attached)
    });
    let (day, attached) = opened.await.map_err(ApiError::internal)??;
    let day = day.ok_or_else(ApiError::not_found)?;
    let watched = Watched::Stock(day.symbol().to_string());
    Ok((watched, ReplayDay::Stock(Arc::new(day)), attached))
}

fn unconfigured() -> ApiError {
    ApiError::unconfigured("the archive is not configured")
}

pub async fn open(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<NewReplay>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let date = parse_date(&body.date).ok_or_else(|| refused("date", "not a date"))?;
    if is_live(&body) {
        return open_live(&state, &signed, &body, date).await;
    }
    let (body, run_day) = as_the_run_s_day(&state, &signed, body, date).await?;
    let (status, Json(mut answer)) = opened_day(&state, &signed, &body, date).await?;
    if let Some(run_day) = run_day {
        answer["run_day"] = run_day;
    }
    Ok((status, Json(answer)))
}

async fn opened_day(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    date: Date,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if candles_asked(body.source.as_deref())? {
        return open_candles(state, signed, body, date).await;
    }
    let indices = state
        .sources
        .as_ref()
        .ok_or_else(unconfigured)?
        .archive
        .join(INDICES);
    let most = most_replays(state).await?;
    let index = Underlying::from_name(&body.underlying)
        .filter(|underlying| indices.join(underlying.name()).is_dir());
    let watching = match index {
        Some(underlying) => index_day(state, signed, body, underlying, date).await?,
        None => stock_day(state, signed, body, date).await?,
    };
    let answer = session_opened(state, signed, most, watching).await?;
    Ok((StatusCode::CREATED, Json(answer)))
}

async fn futures_held(
    state: &AppState,
    watched: &Watched,
    day: &ReplayDay,
) -> Result<Futures, ApiError> {
    let (symbol, date) = match (day, watched) {
        (ReplayDay::Chain(held), Watched::Index(underlying)) => (underlying.name(), held.date()),
        (ReplayDay::Chain(held), Watched::Stock(name)) => (name.as_str(), held.date()),
        (ReplayDay::Stock(stock), _) => {
            return Ok(Futures::Held(FutureTape::new(
                stock.days(),
                STOCKS,
                stock.row(),
            )));
        }
        (ReplayDay::Candles(day), Watched::Index(_)) => {
            return Ok(candle_tape(day, MatrixKind::IndexFno));
        }
        (ReplayDay::Candles(day), Watched::Stock(_)) => return Ok(candle_tape(day, STOCKS)),
    };
    let symbol = symbol.to_string();
    let sources = state.sources.clone().ok_or_else(unconfigured)?;
    let store = state.cache_dir.clone().map(|cache| (cache, LIMIT_BYTES));
    let opened = tokio::task::spawn_blocking(move || {
        futures_of(Asked {
            archive: &sources.archive,
            store,
            kind: MatrixKind::IndexFno,
            symbol: &symbol,
            date,
        })
    });
    opened.await.map_err(ApiError::internal)
}

async fn manual_rows(
    state: &AppState,
    watched: &Watched,
    day: &ReplayDay,
) -> Result<ManualRows, ApiError> {
    let date = day.date();
    let pool = state.pool()?;
    let internal = |error: tables::TablesError| ApiError::internal(error);
    let (underlying, kind) = match watched {
        Watched::Index(underlying) => (underlying.name().to_string(), UnderlyingKind::Index),
        Watched::Stock(symbol) => (symbol.clone(), UnderlyingKind::Stock),
    };
    let splits = stock_splits::rows(pool).await.map_err(internal)?;
    let rows = ManualRows {
        kind,
        exchange: exchange_of(kind, &underlying),
        underlying,
        date,
        sessions: tables::sessions(pool).await.map_err(internal)?,
        holidays: tables::holidays(pool).await.map_err(internal)?,
        lot_sizes: tables::lot_sizes(pool).await.map_err(internal)?,
        rates: tables::risk_free_rates(pool).await.map_err(internal)?,
        charges: tables::charges(pool).await.map_err(internal)?,
        futures: futures_held(state, watched, day).await?,
        pricing: OptionPricing::of(day),
        priced: Priced::of_day(day),
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
    };
    Ok(manual_with_stand_ins(rows, day, &splits))
}

pub(super) async fn session_opened(
    state: &AppState,
    signed: &SignedIn,
    most: usize,
    watching: Watching,
) -> Result<Value, ApiError> {
    let (watched, day, attached) = watching;
    let attached = attached
        .map(|attached| attached_with_stand_ins(attached, &day))
        .transpose()?;
    let manual = match attached {
        Some(_) => None,
        None => Some(manual_rows(state, &watched, &day).await?),
    };
    let opened = state.replays.open(NewSession {
        owner: signed.user.id,
        most,
        watched,
        day,
        clock: state.clock.clone(),
        attached,
        manual,
    });
    let opened = opened.map_err(|_| {
        ApiError::limit_reached("the replays open hold all the memory set aside for them")
    })?;
    let mut answer = json!({
        "replay_id": opened.handle.id,
        "grid": opened.grid,
        "chain": opened.chain,
    });
    if let Some(closed) = opened.closed.first() {
        answer["closed_replay_id"] = json!(closed);
    }
    Ok(answer)
}
