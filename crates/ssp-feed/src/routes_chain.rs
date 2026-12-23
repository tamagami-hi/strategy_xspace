use crate::envelope::{Meta, Params, RequestId, answer};
use crate::http::{FeedState, blocking};
use crate::routes::{respond, untrusted_allowed};
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::header::ist_date;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::close_greeks::SideGreeks;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::Origin;
use ssp_core::feed::candle_chain::{CandleChain, CandleLeg, ChainAsk, NOT_COMPUTED};
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::feed::chain::{Cell as ChainCell, ChainAnswer, ChainQuery, Strikes};
use ssp_core::feed::time::parse_instant;
use ssp_core::greeks::Unknown;
use ssp_core::market_table::minutes::Pricing;

const CANDLES: &str = "candles";

#[derive(Debug, Deserialize)]
pub struct ChainParams {
    underlying: String,
    ts: String,
    strikes: Option<String>,
    greeks: Option<String>,
    allow_untrusted: Option<String>,
    source: Option<String>,
}

fn chain_cell(cell: &ChainCell) -> Value {
    let mut object = Map::new();
    for (column, price) in &cell.prices {
        if let Some(price) = price {
            object.insert(column.name().to_string(), json!(price));
        }
    }
    for (column, quantity) in &cell.quantities {
        object.insert(column.name().to_string(), json!(quantity));
    }
    if let Some(Err(unknown)) = &cell.greeks {
        object.insert("greeks_unknown".to_string(), json!(unknown.code()));
    }
    if let Some(Ok(greeks)) = &cell.greeks {
        for (name, value) in [
            ("iv", greeks.iv),
            ("delta", greeks.delta),
            ("gamma", greeks.gamma),
            ("theta", greeks.theta),
            ("vega", greeks.vega),
            ("rho", greeks.rho),
        ] {
            object.insert(name.to_string(), json!(value));
        }
    }
    Value::Object(object)
}

pub(crate) fn chain_json(chain: &ChainAnswer) -> Value {
    let strikes: Vec<Value> = chain
        .strikes
        .iter()
        .map(|row| {
            json!({
                "strike_paise": row.strike_paise,
                "ce": chain_cell(&row.call),
                "pe": chain_cell(&row.put),
            })
        })
        .collect();
    let mut data = json!({
        "ts": chain.ts_ms,
        "expiry": chain.expiry.to_string(),
        "strikes": strikes,
    });
    if let Some(spot) = chain.spot_paise {
        data["spot_paise"] = json!(spot);
    }
    if let Some(vix) = chain.vix_x100 {
        data["vix_x100"] = json!(vix);
    }
    if let Some(forward) = chain.forward_paise {
        data["forward_paise"] = json!(forward);
    }
    data
}

pub async fn chain(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Params(query): Params<ChainParams>,
) -> Response {
    let answered = async {
        match query.source.as_deref() {
            Some(CANDLES) => return candle_chain(&state, &id, &query).await,
            Some(other) => {
                return Err(FeedError::BadRequest(format!(
                    "{other} is not a source of the chain: ask source=candles or none"
                )));
            }
            None => {}
        }
        let underlying = Underlying::from_name(&query.underlying).ok_or_else(|| {
            FeedError::BadRequest(format!("{} is not an underlying", query.underlying))
        })?;
        let asked = ChainQuery {
            underlying,
            ts_ms: parse_instant(&query.ts)?,
            strikes: Strikes::parse(query.strikes.as_deref().unwrap_or("all"))?,
            greeks: query.greeks.as_deref() == Some("1"),
            allow_untrusted: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        let (feed, tables) = (state.feed()?, state.tables());
        let files = state.candles.clone();
        let chain = blocking(move || {
            feed.chain(&asked, &tables.rates, &tables.sessions)
                .map_err(|error| pointed(error, files.as_deref(), &asked))
        })
        .await?;
        let mut meta = Meta::new(if chain.stored { "store" } else { "archive" }, &id);
        meta.origin = Some(Origin::Chain(underlying).name());
        meta.axis_untrusted = chain.axis_untrusted;
        meta.as_of_ts = Some(asked.ts_ms);
        Ok(answer(chain_json(&chain), &meta))
    };
    respond(&id, answered.await)
}

fn pointed(error: FeedError, files: Option<&CandleFiles>, asked: &ChainQuery) -> FeedError {
    let FeedError::NoData(message) = &error else {
        return error;
    };
    let held = ist_date(asked.ts_ms)
        .zip(files)
        .is_some_and(|(date, files)| files.holds_chain_day(asked.underlying.name(), date));
    match held {
        true => FeedError::NoData(format!(
            "{message}; the candle files hold this day: ask source=candles"
        )),
        false => error,
    }
}

async fn candle_chain(
    state: &FeedState,
    id: &RequestId,
    query: &ChainParams,
) -> Result<Response, FeedError> {
    let files = state
        .candles
        .clone()
        .ok_or_else(|| FeedError::Unconfigured("no candle data".to_string()))?;
    if state.lists.is_index_alone(&query.underlying) {
        return Err(FeedError::BadRequest(format!(
            "{} is an index served by its spot alone: its chain is not served",
            query.underlying
        )));
    }
    let ask = ChainAsk {
        ts_ms: parse_instant(&query.ts)?,
        strikes: Strikes::parse(query.strikes.as_deref().unwrap_or("all"))?,
        greeks: query.greeks.as_deref() == Some("1"),
    };
    let tables = state.tables();
    let name = query.underlying.clone();
    let chain = blocking(move || {
        let pricing = Pricing {
            rates: &tables.rates,
            sessions: &tables.sessions,
        };
        files.chain_at(&name, ask, pricing)
    })
    .await?;
    let mut meta = Meta::new(CANDLES, id);
    meta.as_of_ts = Some(ask.ts_ms);
    meta.refused_frames = Some(chain.refused_frames);
    Ok(answer(candle_json(&chain), &meta))
}

fn leg_json(leg: &CandleLeg) -> Value {
    let cell = &leg.cell;
    let mut object = Map::new();
    let prices = [
        ("open", cell.open()),
        ("high", cell.high()),
        ("low", cell.low()),
        ("close", cell.close()),
    ];
    for (name, price) in prices {
        if let Some(price) = price {
            object.insert(name.to_string(), json!(price));
        }
    }
    for (name, count) in [("volume", cell.volume()), ("oi", cell.oi())] {
        if let Some(count) = count {
            object.insert(name.to_string(), json!(count));
        }
    }
    if let Some(greeks) = &leg.greeks {
        greeks_into(&mut object, greeks, leg);
    }
    Value::Object(object)
}

fn greeks_into(object: &mut Map<String, Value>, greeks: &SideGreeks, leg: &CandleLeg) {
    let cell = &leg.cell;
    let values = [
        ("iv", greeks.iv),
        ("delta", greeks.delta),
        ("gamma", cell.gamma()),
        ("theta", cell.theta()),
        ("vega", cell.vega()),
    ];
    for (name, value) in values {
        if let Some(value) = value {
            object.insert(name.to_string(), json!(value));
        }
    }
    if greeks.iv_computed {
        object.insert("iv_computed".to_string(), json!(true));
    }
    if greeks.delta_computed {
        object.insert("delta_computed".to_string(), json!(true));
    }
    let unknown = match (greeks.missing, leg.not_computed) {
        (Some(missing), _) => Some(Unknown::code(missing)),
        (None, true) => Some(NOT_COMPUTED),
        (None, false) => None,
    };
    if let Some(unknown) = unknown {
        object.insert("greeks_unknown".to_string(), json!(unknown));
    }
}

fn candle_json(chain: &CandleChain) -> Value {
    let strikes: Vec<Value> = chain
        .strikes
        .iter()
        .map(|row| {
            json!({
                "strike_paise": row.strike_paise,
                "ce": leg_json(&row.call),
                "pe": leg_json(&row.put),
            })
        })
        .collect();
    let mut data = json!({
        "ts": chain.ts_ms,
        "expiry": chain.expiry.to_string(),
        "strikes": strikes,
    });
    if let Some(spot) = chain.spot_paise {
        data["spot_paise"] = json!(spot);
    }
    if let Some(vix) = chain.vix_x100 {
        data["vix_x100"] = json!(vix);
    }
    data
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes_chain.rs"]
mod tests;
