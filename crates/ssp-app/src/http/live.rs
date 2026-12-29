use crate::auth::session::SignedIn;
use crate::db::users::ADMIN;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::live::desk::{Reader, index_exchange};
use crate::replay::whatif::installed::Standing;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::layout::Underlying;
use ssp_core::live::quotes::{Quote, Quotes};
use ssp_core::view::atm::atm_of;

const NO_RULE: &str = "no_rule";
const NOT_TRADED: &str = "not_traded_today";
const NO_PRICE: &str = "no_price_yet";
const MILLIS: u64 = 1_000;

#[derive(Debug, Deserialize)]
pub struct ChainAsked {
    pub underlying: String,
}

fn refused(
    state: &AppState,
    standing: &Standing,
    view: &Value,
    name: &str,
) -> Option<&'static str> {
    let desk = match standing {
        Standing::BeingRead => return None,
        Standing::Absent(why) => return Some(why.name()),
        Standing::Installed(desk) => desk,
    };
    if desk.installed.ground.index().name() != name {
        return Some(NO_RULE);
    }
    let board = state.boards.of(Underlying::from_name(name)?)?;
    let is_today = view["date"] == json!(board.date.to_string());
    board.refused().filter(|_| is_today)
}

pub async fn status(State(state): State<AppState>, signed_in: SignedIn) -> Json<Value> {
    let reader = match signed_in.user.role == ADMIN {
        true => Reader::Admin,
        false => Reader::Others,
    };
    let mut view = state.live.view(reader, state.clock.now());
    let standing = state.what_if.standing();
    let underlyings = view["underlyings"].as_array().cloned().unwrap_or_default();
    let filled = underlyings.into_iter().map(|mut day| {
        let name = day["underlying"].as_str().unwrap_or_default();
        day["refused"] = json!(refused(&state, &standing, &view, name));
        day
    });
    view["underlyings"] = filled.collect();
    view["snapshots"] = json!(state.boards.snapshots());
    Json(view)
}

fn side(quote: &Quote) -> Value {
    let missing = match (quote.last, quote.heard) {
        (Some(_), _) => None,
        (None, Some(_)) => Some(NOT_TRADED),
        (None, None) => Some(NO_PRICE),
    };
    json!({
        "price_paise": quote.last,
        "heard_ts": quote.heard.map(|heard| heard * MILLIS),
        "missing": missing,
    })
}

fn at_the_money(quotes: &Quotes) -> Option<i64> {
    let strikes: Vec<i64> = quotes.strikes.iter().map(|(strike, _)| *strike).collect();
    let at = atm_of(&strikes, quotes.index?).ok()?;
    Some(strikes[at])
}

pub async fn chain(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<ChainAsked>,
) -> Result<Json<Value>, ApiError> {
    let underlying = Underlying::from_name(&asked.underlying);
    let underlying = underlying.filter(|underlying| index_exchange(*underlying).is_some());
    let underlying = underlying.ok_or_else(ApiError::not_found)?;
    let held = state.live.quotes(underlying);
    let from = held.as_ref().map(|(from, _)| from.name());
    let quotes = held.as_ref().map(|(_, quotes)| quotes.as_ref());
    let strikes = quotes.into_iter().flat_map(|quotes| &quotes.strikes);
    let rows = strikes.map(|(strike, [call, put])| {
        json!({
            "strike_paise": strike,
            "ce": call.as_ref().map(side),
            "pe": put.as_ref().map(side),
        })
    });
    Ok(Json(json!({
        "underlying": underlying.name(),
        "now_ts": state.clock.now().unix_timestamp() * MILLIS as i64,
        "ts": quotes.map(|quotes| quotes.second * MILLIS),
        "from": from,
        "expiry": quotes.map(|quotes| quotes.expiry.to_string()),
        "index_paise": quotes.and_then(|quotes| quotes.index),
        "vix_x100": quotes.and_then(|quotes| quotes.vix),
        "at_the_money_paise": quotes.and_then(at_the_money),
        "strikes": rows.collect::<Vec<Value>>(),
    })))
}
