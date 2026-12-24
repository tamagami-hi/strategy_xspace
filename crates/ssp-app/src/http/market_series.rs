use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::candle_bars::{self, CANDLES};
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::market_data::{feed_of, key_named};
use crate::http::replays::scanned::chain_scanned;
use crate::jobs::transcode::parse_date;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::layout::Underlying;
use ssp_core::clock::unix_second;
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::feed::address::Origin;
use ssp_core::feed::candles::{CandleFrame, CandleQuery};
use ssp_core::feed::chain::{Cell, ChainAnswer, ChainQuery, Strikes};
use ssp_core::feed::field::Field;
use ssp_core::feed::series::{Asked, Level, Range, Value as FeedValue};
use ssp_core::instrument::InstrumentKey;
use ssp_core::instrument::of_day::option_key;
use ssp_core::tables::{RiskFreeRateRow, rate_in_force};
use time::macros::format_description;
use time::{Date, OffsetDateTime, Time};

const DAY_MILLIS: u64 = 86_400_000;
const DERIVED: &str = "derived";
const MILLIS: u64 = 1_000;

#[derive(Debug, Deserialize)]
pub struct ChainParams {
    pub underlying: String,
    pub ts: Option<u64>,
    pub date: Option<String>,
    pub time: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SeriesParams {
    pub key: String,
    pub date: String,
    pub fields: String,
    pub from_ts: Option<u64>,
    pub to_ts: Option<u64>,
    pub origin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BarsParams {
    pub key: String,
    pub date: String,
    pub timeframe: String,
    pub source: Option<String>,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the request is refused", vec![detail(path, problem)])
}

fn day_of(text: &str) -> Result<Date, ApiError> {
    parse_date(text).ok_or_else(|| refused("date", "not a date"))
}

fn start_ms(date: Date) -> u64 {
    unix_second(date, Time::MIDNIGHT) * MILLIS
}

fn side_view(cell: &Cell, key: Option<&InstrumentKey>) -> Value {
    let mut side = Map::new();
    side.insert("key".to_string(), json!(key.map(ToString::to_string)));
    for (column, price) in &cell.prices {
        side.insert(format!("{}_paise", column.name()), json!(price));
    }
    for (column, quantity) in &cell.quantities {
        side.insert(column.name().to_string(), json!(quantity));
    }
    let greeks = cell.greeks.as_ref();
    let known = greeks.and_then(|greeks| greeks.as_ref().ok());
    let unknown = greeks.and_then(|greeks| greeks.as_ref().err());
    side.insert("iv".to_string(), json!(known.map(|greeks| greeks.iv)));
    side.insert("delta".to_string(), json!(known.map(|greeks| greeks.delta)));
    side.insert(
        "greeks_unknown".to_string(),
        json!(unknown.map(|unknown| unknown.code())),
    );
    Value::Object(side)
}

pub(crate) fn chain_view(
    underlying: Underlying,
    chain: &ChainAnswer,
    rates: &[RiskFreeRateRow],
    date: Date,
) -> Value {
    let name = underlying.name();
    let classified = exchange_of(UnderlyingKind::Index, name).is_some();
    let key = |strike_paise: i64, side: Side| {
        let key = option_key(name, chain.expiry, strike_paise, side).ok();
        key.filter(|_| classified)
    };
    let strikes: Vec<Value> = chain
        .strikes
        .iter()
        .map(|row| {
            json!({
                "strike_paise": row.strike_paise,
                "ce": side_view(&row.call, key(row.strike_paise, Side::Call).as_ref()),
                "pe": side_view(&row.put, key(row.strike_paise, Side::Put).as_ref()),
            })
        })
        .collect();
    json!({
        "ts": chain.ts_ms,
        "spot_paise": chain.spot_paise,
        "vix_x100": chain.vix_x100,
        "expiry": chain.expiry.to_string(),
        "forward_paise": chain.forward_paise,
        "risk_free_rate_ppb": rate_in_force(rates, date).map(|row| row.rate_ppb),
        "strikes": strikes,
    })
}

fn date_of_ms(ts_ms: u64) -> Result<Date, ApiError> {
    let second = i64::try_from(ts_ms / MILLIS).ok();
    let at = second.and_then(|second| OffsetDateTime::from_unix_timestamp(second).ok());
    let at = at.ok_or_else(|| {
        ApiError::validation("the chain is refused", vec![detail("ts", "not a time")])
    })?;
    Ok(at.to_offset(ssp_core::archive::chain::header::IST).date())
}

pub(crate) async fn chain_at(
    state: &AppState,
    underlying: Underlying,
    ts_ms: u64,
) -> Result<Value, ApiError> {
    chain_scanned(state, underlying, date_of_ms(ts_ms)?).await?;
    let pool = state.pool()?;
    let rates = tables::risk_free_rates(pool)
        .await
        .map_err(ApiError::internal)?;
    let sessions = tables::sessions(pool).await.map_err(ApiError::internal)?;
    let feed = feed_of(state)?;
    let query = ChainQuery {
        underlying,
        ts_ms,
        strikes: Strikes::All,
        greeks: true,
        allow_untrusted: false,
    };
    tokio::task::spawn_blocking(move || {
        let chain = feed
            .chain(&query, &rates, &sessions)
            .map_err(ApiError::from_feed)?;
        let date = date_of_ms(ts_ms)?;
        Ok(chain_view(underlying, &chain, &rates, date))
    })
    .await
    .map_err(ApiError::internal)?
}

fn instant_of(asked: &ChainParams) -> Result<u64, ApiError> {
    if let Some(ts) = asked.ts {
        return Ok(ts);
    }
    let (Some(date), Some(time)) = (&asked.date, &asked.time) else {
        return Err(refused("ts", "send ts, or date and time"));
    };
    let time = Time::parse(time, format_description!("[hour]:[minute]:[second]"))
        .map_err(|_| refused("time", "HH:MM:SS"))?;
    Ok(unix_second(day_of(date)?, time) * MILLIS)
}

pub async fn chain(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<ChainParams>,
) -> Result<Json<Value>, ApiError> {
    let ts_ms = instant_of(&asked)?;
    let underlying = Underlying::from_name(&asked.underlying).ok_or_else(ApiError::not_found)?;
    Ok(Json(chain_at(&state, underlying, ts_ms).await?))
}

fn value_of(value: Option<&FeedValue>) -> Value {
    match value {
        Some(FeedValue::Price(price)) => json!(price),
        Some(FeedValue::Quantity(quantity)) => json!(quantity),
        Some(FeedValue::Depth(levels)) => Value::Array(levels.iter().map(depth_level).collect()),
        None => Value::Null,
    }
}

fn depth_level(level: &Level) -> Value {
    json!({
        "bid_paise": level.bid_price,
        "bid_qty": level.bid_qty,
        "bid_orders": level.bid_orders,
        "ask_paise": level.ask_price,
        "ask_qty": level.ask_qty,
        "ask_orders": level.ask_orders,
    })
}

fn resolved(text: &str, origin: Option<&str>) -> Result<(InstrumentKey, Origin), ApiError> {
    let key = key_named("key", text)?;
    let asked = origin.map(Origin::parse).transpose();
    let origin = Origin::of(&key, asked.map_err(ApiError::from_feed)?);
    Ok((key, origin.map_err(ApiError::from_feed)?))
}

pub async fn series(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<SeriesParams>,
) -> Result<Json<Value>, ApiError> {
    let start = start_ms(day_of(&asked.date)?);
    let feed = feed_of(&state)?;
    let (key, origin) = resolved(&asked.key, asked.origin.as_deref())?;
    let names: Vec<String> = asked.fields.split(',').map(str::to_string).collect();
    let fields: Result<Vec<Field>, _> = names
        .iter()
        .map(|name| Field::parse(name, &key, origin))
        .collect();
    let one = Asked {
        key,
        origin,
        fields: fields.map_err(ApiError::from_feed)?,
    };
    let range = Range {
        from_ms: asked.from_ts.unwrap_or(start).max(start),
        to_ms: asked.to_ts.unwrap_or(u64::MAX).min(start + DAY_MILLIS - 1),
        allow_untrusted: false,
    };
    let read = tokio::task::spawn_blocking(move || feed.read(&[one], range))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let rows: Vec<Value> = read
        .rows
        .iter()
        .map(|row| {
            let mut object = Map::new();
            object.insert("ts".to_string(), json!(row.timestamp_ms));
            for (name, value) in names.iter().zip(&row.values) {
                object.insert(name.clone(), value_of(value.as_ref()));
            }
            Value::Object(object)
        })
        .collect();
    let gaps: Vec<Value> = read
        .gaps
        .iter()
        .map(|gap| json!([gap.from_ms, gap.to_ms]))
        .collect();
    Ok(Json(json!({ "rows": rows, "gaps": gaps })))
}

pub async fn bars(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<BarsParams>,
) -> Result<Json<Value>, ApiError> {
    let source = asked.source.as_deref().unwrap_or(DERIVED);
    if source == CANDLES {
        let (key, date) = (key_named("key", &asked.key)?, day_of(&asked.date)?);
        let answer = candle_bars::answer(&state, key, date, &asked.timeframe);
        return answer.await.map(Json);
    }
    if source != DERIVED {
        return Err(refused("source", "derived or candles"));
    }
    let start = start_ms(day_of(&asked.date)?);
    let frame = CandleFrame::parse(&asked.timeframe).map_err(ApiError::from_feed)?;
    let feed = feed_of(&state)?;
    let picked = resolved(&asked.key, None)?;
    let sessions = tables::sessions(state.pool()?)
        .await
        .map_err(ApiError::internal)?;
    let query = CandleQuery {
        frame,
        from_ms: start,
        to_ms: start + DAY_MILLIS - 1,
        allow_untrusted: false,
    };
    let candles = tokio::task::spawn_blocking(move || feed.candles(&[picked], query, &sessions))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let bars: Vec<Value> = candles
        .rows
        .iter()
        .map(|candle| {
            let bar = candle.bar;
            json!({
                "ts": bar.start * MILLIS,
                "open_paise": bar.open,
                "high_paise": bar.high,
                "low_paise": bar.low,
                "close_paise": bar.close,
                "volume": bar.volume,
                "partial": bar.partial,
                "gapped": bar.gapped,
            })
        })
        .collect();
    Ok(Json(json!({ "source": source, "bars": bars })))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/market_series.rs"]
mod tests;
