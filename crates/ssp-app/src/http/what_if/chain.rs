use super::NOT_BUILT_YET;
use super::line::{On, PlaceAsked, Read, drawn, to_paise, traded};
use super::picture::{in_steps, to_millionths};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::price::Contract;
use uuid::Uuid;

const HALTED: &str = "halted";
const NOT_TRADED: &str = "not_traded";
const NO_VOLATILITY: &str = "no_smile";

#[derive(Debug, Deserialize)]
pub struct ChainAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
    pub spread: Option<u8>,
}

fn side(read: &Read<'_>, on: &On<'_>, contract: Contract) -> Value {
    let legs = [contract];
    let (price, at_the_start, yearly, beyond) = match on {
        On::Line(line) => (
            line.price(&legs, read.minute),
            line.price(&legs, 0),
            line.stood(contract, read.minute).map(|stood| stood.yearly),
            line.pricer.is_beyond(contract.strike),
        ),
        On::Real(there) => {
            let formula = read.steps(&there.known).by_the_formula(contract);
            (
                traded(&there.known, &legs),
                traded(read.known, &legs),
                formula.map(|(yearly, _)| yearly),
                false,
            )
        }
    };
    let no_price = match on {
        On::Line(_) => HALTED,
        On::Real(_) => NOT_TRADED,
    };
    let mut missing = Map::new();
    let mut lacks = |name: &str, reason: &str| missing.insert(name.to_string(), json!(reason));
    if price.is_none() {
        lacks("price", no_price);
    }
    if at_the_start.is_none() {
        lacks("at_the_start", no_price);
    }
    if yearly.is_none() {
        lacks(
            "iv",
            if price.is_none() {
                no_price
            } else {
                NO_VOLATILITY
            },
        );
    }
    json!({
        "price_paise": price,
        "at_the_start_paise": at_the_start,
        "iv": yearly.map(to_millionths),
        "beyond_traded_strikes": beyond,
        "missing": missing,
    })
}

fn answer(read: &Read<'_>, with_the_spread: bool) -> Value {
    let prices = read.known.prices();
    let both = prices.calls.iter().zip(&prices.puts);
    let listed = prices.strikes.iter().zip(both);
    let listed = listed.filter(|(_, (call, put))| call.is_some() || put.is_some());
    let on = read.on();
    let (reached, missing) = match &on {
        Ok(on) => (Some(on), None),
        Err(reason) => (None, Some(*reason)),
    };
    let strikes = listed.map(|(strike, _)| *strike);
    let strikes: Vec<f64> = strikes.filter(|_| reached.is_some()).collect();
    let forward = reached.and_then(|on| on.forward(read.minute));
    let nearest = forward.and_then(|forward| {
        let both = |strike: &f64| {
            let sides = [Side::Call, Side::Put].iter();
            sides
                .clone()
                .all(|side| prices.price(*side, *strike).is_some())
        };
        let away = |strike: &f64| (strike - forward).abs();
        let priced = strikes.iter().copied().filter(both);
        priced.min_by(|a, b| away(a).total_cmp(&away(b)))
    });
    let rows = reached.into_iter().flat_map(|on| {
        strikes.iter().map(move |strike| {
            let of = |side| Contract {
                side,
                strike: *strike,
            };
            json!({
                "strike_paise": to_paise(*strike),
                "ce": side(read, on, of(Side::Call)),
                "pe": side(read, on, of(Side::Put)),
            })
        })
    });
    let unbuilt = with_the_spread.then_some(("spread", NOT_BUILT_YET));
    let missing = missing.map(|reason| ("strikes", reason));
    let missing = unbuilt.into_iter().chain(missing);
    let missing = missing.map(|(name, reason)| (name.to_string(), json!(reason)));
    json!({
        "version": read.shown.version,
        "line": read.line_name(),
        "ts": read.ts(),
        "spot_paise": reached.and_then(|on| on.spot(read.minute)).map(in_steps),
        "at_the_money_paise": nearest.map(to_paise),
        "spread_added": false,
        "strikes": rows.collect::<Vec<Value>>(),
        "missing": missing.collect::<Map<String, Value>>(),
    })
}

pub async fn chain(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<ChainAsked>,
) -> Result<Json<Value>, ApiError> {
    let with_the_spread = asked.spread.is_some_and(|spread| spread != 0);
    let place = PlaceAsked {
        line: asked.line,
        ts: asked.ts,
        version: asked.version,
    };
    let drawn = drawn(&state, &signed, (id, &place)).await?;
    let answered = drawn.read(Vec::new(), move |read| Ok(answer(read, with_the_spread)));
    answered.await.map(Json)
}
