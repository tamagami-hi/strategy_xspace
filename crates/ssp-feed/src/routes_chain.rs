use crate::envelope::{Meta, Params, RequestId, answer};
use crate::http::{FeedState, blocking};
use crate::routes::{respond, untrusted_allowed};
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::layout::Underlying;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::Origin;
use ssp_core::feed::chain::{Cell as ChainCell, ChainAnswer, ChainQuery, Strikes};
use ssp_core::feed::time::parse_instant;

#[derive(Debug, Deserialize)]
pub struct ChainParams {
    underlying: String,
    ts: String,
    strikes: Option<String>,
    greeks: Option<String>,
    allow_untrusted: Option<String>,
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
        let chain = blocking(move || feed.chain(&asked, &tables.rates, &tables.sessions)).await?;
        let mut meta = Meta::new(if chain.stored { "store" } else { "archive" }, &id);
        meta.origin = Some(Origin::Chain(underlying).name());
        meta.axis_untrusted = chain.axis_untrusted;
        meta.as_of_ts = Some(asked.ts_ms);
        Ok(answer(chain_json(&chain), &meta))
    };
    respond(&id, answered.await)
}
