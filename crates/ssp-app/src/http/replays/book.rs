use super::{answered, refused, session_of};
use crate::auth::session::SignedIn;
use crate::db::freeze_rows::freeze_rows;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::jobs::transcode::parse_date;
use crate::replay::Handle;
use crate::replay::book::{Contract, Exit, ExitReason, Instrument, side_named};
use crate::replay::book_charges::{BookPlan, Charging};
use crate::replay::book_view::{FORMAT, VERSION};
use crate::replay::grid::MILLIS;
use crate::replay::manual::{Asked, BookAsked, Imported, ImportedLeg};
use axum::Json;
use axum::extract::State;
use axum::http::header::CONTENT_DISPOSITION;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::instrument::InstrumentKey;
use ssp_core::instrument::key::{Kind, OptionSide};
use ssp_core::results::fills::Side;
use uuid::Uuid;

const ORDER_REFUSED: &str = "order_refused";
const BOOK_REFUSED: &str = "book_refused";
const EXPORTED: &str = "json";
const MOST_MILLIS: u64 = i64::MAX as u64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentBody {
    pub kind: String,
    pub expiry: String,
    #[serde(default)]
    pub strike_paise: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderBody {
    pub instrument: InstrumentBody,
    pub side: String,
    pub lots: i64,
    #[serde(default)]
    pub ts: Option<u64>,
    #[serde(default)]
    pub key: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargesBody {
    pub on: bool,
    #[serde(default)]
    pub brokerage_plan_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct BookParams {
    pub format: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExitBody {
    pub ts: u64,
    pub lots: i64,
    pub price_paise: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegInstrumentBody {
    pub kind: String,
    pub expiry: String,
    #[serde(default)]
    pub strike_paise: Option<i64>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub underlying: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegBody {
    pub instrument: LegInstrumentBody,
    pub side: String,
    pub lots: i64,
    pub entry_paise: i64,
    pub entry_ts: u64,
    #[serde(default)]
    pub exits: Vec<ExitBody>,
}

#[derive(Debug, Deserialize)]
pub struct BookBody {
    pub format: String,
    pub version: u32,
    pub underlying: String,
    pub date: String,
    pub legs: Vec<LegBody>,
}

fn instrument_of(body: &InstrumentBody, at: &str) -> Result<Instrument, ApiError> {
    contract_of(&body.kind, &body.expiry, body.strike_paise, at)
}

fn contract_of(
    kind: &str,
    expiry: &str,
    strike_paise: Option<i64>,
    at: &str,
) -> Result<Instrument, ApiError> {
    let path = |field: &str| format!("{at}.{field}");
    let expiry = parse_date(expiry);
    let expiry = expiry.ok_or_else(|| refused(&path("expiry"), "a date, YYYY-MM-DD"))?;
    let option = |side| match strike_paise {
        Some(strike_paise) if strike_paise > 0 => Ok(Contract::Option { side, strike_paise }),
        _ => Err(refused(
            &path("strike_paise"),
            "a strike in paise, needed for an option",
        )),
    };
    let contract = match kind {
        "CE" => option(ChainSide::Call)?,
        "PE" => option(ChainSide::Put)?,
        "FUT" if strike_paise.is_none() => Contract::Future,
        "FUT" => return Err(refused(&path("strike_paise"), "a future has no strike")),
        _ => return Err(refused(&path("kind"), "CE, PE or FUT")),
    };
    Ok(Instrument { expiry, contract })
}

fn side_of(name: &str, path: &str) -> Result<Side, ApiError> {
    side_named(name).ok_or_else(|| refused(path, "buy or sell"))
}

fn lots_of(lots: i64, path: &str) -> Result<i64, ApiError> {
    match lots >= 1 {
        true => Ok(lots),
        false => Err(refused(path, "a whole number of lots from 1")),
    }
}

fn price_of(paise: i64, path: &str) -> Result<i64, ApiError> {
    match paise > 0 {
        true => Ok(paise),
        false => Err(refused(path, "a price in paise, above 0")),
    }
}

fn second_of(ms: u64, path: &str) -> Result<u64, ApiError> {
    match ms <= MOST_MILLIS {
        true => Ok(ms / MILLIS),
        false => Err(refused(path, "a time in milliseconds since 1970")),
    }
}

async fn served(handle: &Handle, asked: BookAsked, code: &'static str) -> Result<Value, ApiError> {
    let answer = handle.book(asked).await.map_err(answered)?;
    answer.map_err(|refusal| ApiError::book_refused(code, refusal.code(), refusal.words()))
}

pub async fn place_order(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<OrderBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let asked = Asked {
        instrument: instrument_of(&body.instrument, "instrument")?,
        side: side_of(&body.side, "side")?,
        lots: lots_of(body.lots, "lots")?,
        second: body.ts.map(|ts| second_of(ts, "ts")).transpose()?,
        key: body.key,
    };
    let answer = served(&handle, BookAsked::Place(asked), ORDER_REFUSED).await?;
    Ok(Json(answer))
}

pub async fn undo_leg(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, leg)): Ids<(Uuid, u16)>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let answer = served(&handle, BookAsked::Undo(leg), BOOK_REFUSED).await?;
    Ok(Json(answer))
}

pub async fn read_book(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<BookParams>,
) -> Result<Response, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    match asked.format.as_deref() {
        None => {
            let answer = served(&handle, BookAsked::Read, BOOK_REFUSED).await?;
            Ok(Json(answer).into_response())
        }
        Some(EXPORTED) => {
            let file = served(&handle, BookAsked::Export, BOOK_REFUSED).await?;
            let (name, date) = (&file["underlying"], &file["date"]);
            let (name, date) = (
                name.as_str().unwrap_or_default(),
                date.as_str().unwrap_or_default(),
            );
            let disposition = format!("attachment; filename=\"book-{name}-{date}.json\"");
            Ok(([(CONTENT_DISPOSITION, disposition)], Json(file)).into_response())
        }
        Some(_) => Err(refused("format", "json, or left out for the book")),
    }
}

fn exit_of(body: &ExitBody, at: &str) -> Result<Exit, ApiError> {
    Ok(Exit {
        second: second_of(body.ts, &format!("{at}.ts"))?,
        lots: lots_of(body.lots, &format!("{at}.lots"))?,
        price_paise: price_of(body.price_paise, &format!("{at}.price_paise"))?,
        reason: ExitReason::Manual,
    })
}

fn names(key: &InstrumentKey, underlying: &str, instrument: &Instrument) -> bool {
    let contract = match instrument.contract {
        Contract::Option { side, strike_paise } => {
            key.kind().is_option()
                && i64::from(key.strike_paise()) == strike_paise
                && key.side() == OptionSide::from(side)
        }
        Contract::Future => matches!(key.kind(), Kind::Fut | Kind::Sfut),
    };
    contract && key.name() == underlying && key.expiry() == Some(instrument.expiry)
}

fn leg_instrument_of(
    body: &LegInstrumentBody,
    underlying: &str,
    at: &str,
) -> Result<Instrument, ApiError> {
    let instrument = contract_of(&body.kind, &body.expiry, body.strike_paise, at)?;
    if body
        .underlying
        .as_deref()
        .is_some_and(|named| named != underlying)
    {
        return Err(refused(
            &format!("{at}.underlying"),
            "the book's underlying",
        ));
    }
    if let Some(text) = &body.key {
        let path = format!("{at}.key");
        let key = InstrumentKey::parse(text)
            .map_err(|error| ApiError::key_refused(&path, text, &error))?;
        if !names(&key, underlying, &instrument) {
            return Err(refused(
                &path,
                "the key of the leg's underlying, kind, expiry and strike",
            ));
        }
    }
    Ok(instrument)
}

fn leg_of(body: &LegBody, underlying: &str, at: &str) -> Result<ImportedLeg, ApiError> {
    let lots = lots_of(body.lots, &format!("{at}.lots"))?;
    let exits = body.exits.iter().enumerate();
    let exits = exits.map(|(index, exit)| exit_of(exit, &format!("{at}.exits[{index}]")));
    let exits = exits.collect::<Result<Vec<Exit>, ApiError>>()?;
    let entry_second = second_of(body.entry_ts, &format!("{at}.entry_ts"))?;
    if let Some(index) = exits.iter().position(|exit| exit.second < entry_second) {
        return Err(refused(
            &format!("{at}.exits[{index}].ts"),
            "before the leg's entry",
        ));
    }
    if exits.iter().map(|exit| exit.lots).sum::<i64>() > lots {
        return Err(refused(
            &format!("{at}.exits"),
            "more lots exited than entered",
        ));
    }
    Ok(ImportedLeg {
        instrument: leg_instrument_of(&body.instrument, underlying, &format!("{at}.instrument"))?,
        side: side_of(&body.side, &format!("{at}.side"))?,
        lots,
        entry_paise: price_of(body.entry_paise, &format!("{at}.entry_paise"))?,
        entry_second,
        exits,
    })
}

pub async fn import_book(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<BookBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    if body.format != FORMAT {
        return Err(refused("format", FORMAT));
    }
    if body.version != VERSION {
        return Err(refused("version", "1"));
    }
    let legs = body.legs.iter().enumerate();
    let legs = legs.map(|(at, leg)| leg_of(leg, &body.underlying, &format!("legs[{at}]")));
    let date = parse_date(&body.date).ok_or_else(|| refused("date", "a date, YYYY-MM-DD"))?;
    let legs = legs.collect::<Result<Vec<ImportedLeg>, ApiError>>()?;
    let imported = Imported {
        underlying: body.underlying,
        date,
        legs,
    };
    let answer = served(&handle, BookAsked::Import(imported), BOOK_REFUSED).await?;
    Ok(Json(answer))
}

async fn charging_of(state: &AppState, body: &ChargesBody) -> Result<Option<Charging>, ApiError> {
    let plan_id = match (body.on, body.brokerage_plan_id) {
        (false, None) => return Ok(None),
        (false, Some(_)) => {
            return Err(refused(
                "brokerage_plan_id",
                "left out while the charges are off",
            ));
        }
        (true, None) => return Ok(Some(Charging::default())),
        (true, Some(plan_id)) => plan_id,
    };
    let found = tables::brokerage_plan(state.pool()?, plan_id).await;
    let found = found.map_err(ApiError::internal)?;
    let (name, rows) =
        found.ok_or_else(|| refused("brokerage_plan_id", "no such brokerage plan"))?;
    let plan = BookPlan {
        id: plan_id,
        name,
        rows,
    };
    let freezes = freeze_rows(state.pool()?).await;
    let freezes = freezes.map_err(ApiError::internal)?;
    Ok(Some(Charging {
        plan: Some(plan),
        freezes,
    }))
}

pub async fn book_charges(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<ChargesBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let charging = charging_of(&state, &body).await?;
    let answer = served(&handle, BookAsked::Charges(charging), BOOK_REFUSED).await?;
    Ok(Json(answer))
}
