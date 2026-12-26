use super::NOT_BUILT_YET;
use super::line::{PlaceAsked, Read, drawn, to_paise};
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
use ssp_core::whatif::picture::LINES;
use ssp_core::whatif::price::Contract;
use ssp_core::whatif::stood::Stood;
use uuid::Uuid;

const HALTED: &str = "halted";
const NO_VOLATILITY: &str = "no_smile";

#[derive(Debug, Deserialize)]
pub struct ChainAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
    pub spread: Option<u8>,
}

fn side(read: &Read<'_>, contract: Contract) -> Value {
    let (path, legs) = (read.path(), [contract]);
    let price = read.shown_price(&legs, (path, read.minute));
    let at_the_start = read.shown_price(&legs, (path, 0));
    let stood = Stood::on_a_line(&read.pricer, contract, (path, read.minute));
    let mut missing = Map::new();
    let mut lacks = |name: &str, reason: &str| missing.insert(name.to_string(), json!(reason));
    if price.is_none() {
        lacks("price", HALTED);
    }
    if at_the_start.is_none() {
        lacks("at_the_start", NO_VOLATILITY);
    }
    if stood.is_none() {
        lacks(
            "iv",
            if price.is_none() {
                HALTED
            } else {
                NO_VOLATILITY
            },
        );
    }
    json!({
        "price_paise": price,
        "at_the_start_paise": at_the_start,
        "iv": stood.map(|stood| to_millionths(stood.yearly)),
        "beyond_traded_strikes": read.pricer.is_beyond(contract.strike),
        "missing": missing,
    })
}

fn answer(read: &Read<'_>, with_the_spread: bool) -> Value {
    let prices = read.known.prices();
    let both = prices.calls.iter().zip(&prices.puts);
    let traded = prices.strikes.iter().zip(both);
    let traded = traded.filter(|(_, (call, put))| call.is_some() || put.is_some());
    let strikes: Vec<f64> = traded.map(|(strike, _)| *strike).collect();
    let spot = read.pricer.path_at(read.path(), read.minute).spot;
    let spot = Some(spot).filter(|spot| !spot.is_nan());
    let forward = spot.map(|spot| spot * read.pricer.carried());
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
    let rows = strikes.iter().map(|strike| {
        let of = |side_of: Side| Contract {
            side: side_of,
            strike: *strike,
        };
        json!({
            "strike_paise": to_paise(*strike),
            "ce": side(read, of(Side::Call)),
            "pe": side(read, of(Side::Put)),
        })
    });
    let missing = match with_the_spread {
        true => json!({"spread": NOT_BUILT_YET}),
        false => json!({}),
    };
    json!({
        "version": read.shown.version,
        "line": LINES[read.line],
        "ts": read.ts(),
        "spot_paise": spot.map(in_steps),
        "at_the_money_paise": nearest.map(to_paise),
        "spread_added": false,
        "strikes": rows.collect::<Vec<Value>>(),
        "missing": missing,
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
    let answered = drawn.read(move |read| Ok(answer(read, with_the_spread)));
    answered.await.map(Json)
}
