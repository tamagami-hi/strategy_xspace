use super::NO_DAY_MEASURED;
use super::line::{On, PlaceAsked, Read, drawn, to_paise, traded};
use super::picture::{in_steps, to_millionths};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::replays::refused;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::whatif::along_spreads::{Spread, Spreads};
use ssp_core::whatif::price::{Contract, shown_paise};
use uuid::Uuid;

const HALTED: &str = "halted";
const NOT_TRADED: &str = "not_traded";
const NO_VOLATILITY: &str = "no_smile";
const A_TRADE: &str = "a_traded_price";
const TIMES: [u8; 4] = [0, 1, 3, 10];
const ONE_OF_TIMES: &str = "0, 1, 3 or 10 times the spread as measured";

#[derive(Debug, Deserialize)]
pub struct ChainAsked {
    pub line: String,
    pub ts: u64,
    pub version: Option<u64>,
    pub spread: Option<u8>,
}

fn spread_of(read: &Read<'_>, on: &On<'_>, of: Contract) -> Result<Spread, &'static str> {
    let On::Line(line) = on else {
        return Err(A_TRADE);
    };
    let spreads = Spreads {
        table: read.installed.spreads.as_ref().ok_or(NO_DAY_MEASURED)?,
        known: read.known,
        behind: &read.shown.setting.start.behind,
        pricer: line.pricer,
    };
    let found = spreads.at(of, (line.path, read.minute));
    found.map_err(|why| why.name())
}

fn side(read: &Read<'_>, (on, times): (&On<'_>, u8), contract: Contract) -> Value {
    let legs = [contract];
    let spread = (times > 0).then(|| spread_of(read, on, contract));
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
    if let Some(Err(reason)) = spread {
        lacks("spread_paise", reason);
    }
    let spread = spread.and_then(Result::ok);
    let whole = |spread: Spread| shown_paise(spread.rupees * f64::from(times));
    json!({
        "price_paise": price,
        "spread_paise": spread.map(whole),
        "spread_days": spread.map(|spread| spread.days),
        "at_the_start_paise": at_the_start,
        "iv": yearly.map(to_millionths),
        "beyond_traded_strikes": beyond,
        "missing": missing,
    })
}

fn answer(read: &Read<'_>, times: u8) -> Value {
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
                "ce": side(read, (on, times), of(Side::Call)),
                "pe": side(read, (on, times), of(Side::Put)),
            })
        })
    });
    let missing = missing.map(|reason| ("strikes".to_string(), json!(reason)));
    json!({
        "version": read.shown.version,
        "line": read.line_name(),
        "ts": read.ts(),
        "spot_paise": reached.and_then(|on| on.spot(read.minute)).map(in_steps),
        "at_the_money_paise": nearest.map(to_paise),
        "strikes": rows.collect::<Vec<Value>>(),
        "missing": missing.into_iter().collect::<Map<String, Value>>(),
    })
}

pub async fn chain(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<ChainAsked>,
) -> Result<Json<Value>, ApiError> {
    let times = asked.spread.unwrap_or_default();
    if !TIMES.contains(&times) {
        return Err(refused("spread", ONE_OF_TIMES));
    }
    let place = PlaceAsked {
        line: asked.line,
        ts: asked.ts,
        version: asked.version,
    };
    let drawn = drawn(&state, &signed, (id, &place)).await?;
    let answered = drawn.read(Vec::new(), move |read| Ok(answer(read, times)));
    answered.await.map(Json)
}
