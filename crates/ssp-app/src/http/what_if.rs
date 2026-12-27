mod chain;
mod line;
mod offer;
mod picture;
mod ranked;
mod reading;
mod setting;
mod time_alone;

use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::replays::{answered, refused, session_of};
use crate::live::standing::State::Closed;
use crate::replay::Handle;
use crate::replay::day::{ReplayDay, Watched};
use crate::replay::grid::MILLIS;
use crate::replay::live::board::{Board, StartError};
use crate::replay::whatif::added::AddedLine;
use crate::replay::whatif::engine::{Of, Picture};
use crate::replay::whatif::installed::{Desk, Rows};
use crate::replay::whatif::shelf::{Answer, Asked, MOST_CHARTS, Shelf};
use crate::replay::whatif::{NotSet, WhatIfAsked};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::whatif::start::Start;
use std::sync::Arc;
use std::time::Duration;
use time::Date;
use uuid::Uuid;

pub use chain::chain;
pub use offer::offer;
pub use reading::reading;

use ranked::Closest;

const REFUSED: &str = "what_if_refused";
const NO_RULE: &str = "no measured rule is installed for this underlying";
const NO_EXPIRY: &str = "the day has no option chain whose expiry is known";
const TAKEN: &str = "another what-if took this one's place";
const STILL_DRAWN: &str = "the picture is still being drawn: ask again";
const NO_SUCH_LINE: &str = "the added line cannot be drawn from this minute";
const NOT_DRAWN: &str = "not_drawn";
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const ONE_OF: &str = "spot, atm_straddle, atm_iv, futures_gap, or ce:, pe: or straddle: with a strike in paise, at most 8 of them";
const NO_ADDED_LINE: &str = "no_added_line";
const NO_DAY_MEASURED: &str = "no_day_measured";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhatIfBody {
    pub seed: Option<u32>,
    pub line: Option<AddedLine>,
}

#[derive(Debug, Deserialize)]
pub struct PictureAsked {
    pub of: String,
}

fn added_line(picture: &Picture) -> Option<&'static str> {
    match &picture.added {
        None => Some(NO_ADDED_LINE),
        Some(Err(reason)) => Some(reason),
        Some(Ok(_)) => None,
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBody {
    pub version: u64,
}

fn not_started(reason: &'static str, words: impl Into<String>) -> ApiError {
    ApiError::book_refused(REFUSED, reason, words.into())
}

fn chain_of(day: &ReplayDay) -> Option<(Date, Date)> {
    match day {
        ReplayDay::Candles(held) => {
            let expiry = held.expiry().filter(|_| held.has_chain());
            Some((held.days().date(), expiry?))
        }
        ReplayDay::Chain(held) => {
            (!held.axis_untrusted()).then(|| (held.date(), held.expiry_date()))
        }
        ReplayDay::Stock(_) => None,
    }
}

async fn desk_of(state: &AppState, watched: &Watched) -> Result<Arc<Desk>, ApiError> {
    let desk = state.what_if.desk().await;
    let desk = desk.filter(|desk| match watched {
        Watched::Index(index) => index.name() == desk.installed.ground.index().name(),
        Watched::Stock(_) => false,
    });
    desk.ok_or_else(|| not_started("no_rule", NO_RULE))
}

async fn start_of(state: &AppState, handle: &Handle, desk: &Desk) -> Result<Arc<Start>, ApiError> {
    if let Some(setting) = handle.shelf().setting() {
        return Ok(Arc::clone(&setting.start));
    }
    let day = handle.day.upgrade();
    let day = day.ok_or_else(|| match handle.board() {
        Some(_) => not_started(NotSet::NoMinuteYet.name(), NotSet::NoMinuteYet.words()),
        None => ApiError::not_found(),
    })?;
    let (date, expiry) = chain_of(&day).ok_or_else(|| not_started("unread", NO_EXPIRY))?;
    drop(day);
    if let Some(board) = handle.board() {
        let today = state.clock.now().to_offset(IST).date();
        let start = board.start(state.pool()?, &desk.installed, (today, expiry));
        let start = start.await;
        return start.map_err(|why| match why {
            StartError::Refused(why) => not_started(why.name(), why.to_string()),
            why => ApiError::internal(why),
        });
    }
    let rows = Rows::read(state.pool()?).await;
    let rows = rows.map_err(ApiError::internal)?;
    let installed = Arc::clone(&desk.installed);
    let start = tokio::task::spawn_blocking(move || installed.start(&rows, date, expiry));
    let start = start.await.map_err(ApiError::internal)?;
    let start = start.map_err(|why| not_started(why.name(), why.to_string()))?;
    Ok(Arc::new(start))
}

fn still_open(state: &AppState, board: &Board) -> Result<(), ApiError> {
    let now = state.clock.now().unix_timestamp();
    let is_open = u64::try_from(now).is_ok_and(|now| now < board.hours.close);
    is_open
        .then_some(())
        .ok_or_else(|| ApiError::live_not_open(Closed.name()))
}

fn seed_of(state: &AppState, handle: &Handle, asked: Option<u32>) -> Result<u64, ApiError> {
    let asked = asked.map(u64::from);
    let Some(board) = handle.board() else {
        return Ok(asked.unwrap_or_else(|| u64::from(Uuid::now_v7().as_u128() as u32)));
    };
    still_open(state, board)?;
    match asked.is_none_or(|asked| asked == board.seed()) {
        true => Ok(board.seed()),
        false => Err(ApiError::live_has_no_clock()),
    }
}

pub(in crate::http) async fn draw_again(
    state: &AppState,
    handle: &Handle,
    board: &Board,
) -> Result<(), ApiError> {
    let desk = desk_of(state, &handle.watched).await?;
    let asked = Asked {
        start: start_of(state, handle, &desk).await?,
        seed: board.seed(),
        line: None,
    };
    let number = ask(handle, &desk, asked).await?;
    let shelf = handle.shelf();
    let first = once(shelf, || shelf.first_of(number)).await?;
    let first = first.ok_or_else(|| ApiError::conflict(TAKEN))?;
    first.map_err(|why| not_started(why.reason, why.words))?;
    Ok(())
}

pub(in crate::http) async fn standing(
    state: &AppState,
    handle: &Handle,
) -> Result<Option<Value>, ApiError> {
    let shelf = handle.shelf();
    let Some(shown) = shelf.shown() else {
        return Ok(None);
    };
    let desk = desk_of(state, &handle.watched).await?;
    setting::answer(state, &desk, shelf, &shown).await.map(Some)
}

async fn once<T>(shelf: &Shelf, found: impl Fn() -> Answer<T>) -> Result<Option<T>, ApiError> {
    let mut told = shelf.listen();
    let wait = async {
        loop {
            match found() {
                Answer::Ready(found) => return Some(found),
                Answer::Gone => return None,
                Answer::NotYet => {}
            }
            told.changed().await.ok()?;
        }
    };
    let waited = tokio::time::timeout(LONGEST_WAIT, wait).await;
    waited.map_err(|_| ApiError::conflict(STILL_DRAWN))
}

pub async fn set(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<WhatIfBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    if let Some(Err((path, problem))) = body.line.as_ref().map(AddedLine::wanted) {
        return Err(refused(path, problem));
    }
    handle.touch(state.clock.now());
    let seed = seed_of(&state, &handle, body.seed)?;
    let desk = desk_of(&state, &handle.watched).await?;
    let before = handle.shelf().setting();
    let asked = Asked {
        start: start_of(&state, &handle, &desk).await?,
        seed,
        line: body.line,
    };
    let number = ask(&handle, &desk, asked).await?;
    let shelf = handle.shelf();
    let first = once(shelf, || shelf.first_of(number)).await?;
    let first = first.ok_or_else(|| ApiError::conflict(TAKEN))?;
    let refused = match &first {
        Err(why) => Some((why.reason, why.words.clone())),
        Ok(shown) => match &shown.picture.added {
            Some(Err(reason)) => Some((*reason, NO_SUCH_LINE.to_string())),
            _ => None,
        },
    };
    match (first, refused) {
        (Ok(shown), None) => Ok(Json(setting::answer(&state, &desk, shelf, &shown).await?)),
        (_, refused) => {
            match before {
                Some(before) => {
                    ask(&handle, &desk, before.asked()).await?;
                }
                None => put_down(&handle).await?,
            }
            let (reason, words) = refused.unwrap_or((NOT_DRAWN, STILL_DRAWN.to_string()));
            Err(not_started(reason, words))
        }
    }
}

async fn ask(handle: &Handle, desk: &Desk, asked: Asked) -> Result<u64, ApiError> {
    let drawer = Arc::clone(&desk.drawer);
    let number = handle.what_if(WhatIfAsked::Set { asked, drawer }).await;
    number
        .map_err(answered)?
        .map_err(|why| match why.is_a_conflict() {
            true => ApiError::conflict(why.words()),
            false => not_started(why.name(), why.words()),
        })
}

async fn put_down(handle: &Handle) -> Result<(), ApiError> {
    let dropped = handle.what_if(WhatIfAsked::Drop).await.map_err(answered)?;
    dropped.map_err(|why| ApiError::conflict(why.words()))?;
    Ok(())
}

pub async fn remove(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    put_down(&handle).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn of_named(name: &str) -> Option<Of> {
    let strike = |text: &str| text.parse::<i64>().ok().filter(|strike| *strike > 0);
    match name.split_once(':') {
        None => match name {
            "spot" => Some(Of::Spot),
            "atm_straddle" => Some(Of::AtmStraddle),
            "atm_iv" => Some(Of::AtmIv),
            "futures_gap" => Some(Of::FuturesGap),
            _ => None,
        },
        Some(("ce", paise)) => strike(paise).map(Of::Call),
        Some(("pe", paise)) => strike(paise).map(Of::Put),
        Some(("straddle", paise)) => strike(paise).map(Of::Straddle),
        Some(_) => None,
    }
}

fn charts_of(text: &str) -> Option<Vec<Of>> {
    let mut asked = Vec::new();
    for name in text.split(',') {
        let of = of_named(name)?;
        if !asked.contains(&of) {
            asked.push(of);
        }
    }
    (asked.len() <= MOST_CHARTS).then_some(asked)
}

pub async fn picture(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<PictureAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let asked = charts_of(&asked.of).ok_or_else(|| refused("of", ONE_OF))?;
    let mut wanted = asked.clone();
    if asked.contains(&Of::Spot) && !asked.contains(&Of::AtmStraddle) {
        wanted.push(Of::AtmStraddle);
    }
    let desk = desk_of(&state, &handle.watched).await?;
    let shelf = handle.shelf();
    let view = once(shelf, || {
        let view = shelf.view(&wanted);
        if matches!(view, Answer::NotYet) {
            desk.drawer.wake();
        }
        view
    });
    let view = view.await?.ok_or_else(ApiError::not_found)?;
    let read = tokio::task::spawn_blocking(move || {
        let closest = Closest::of(&view);
        picture::answer((&view, closest.as_ref()), &desk.installed, &asked)
    });
    read.await.map_err(ApiError::internal)?.map(Json)
}

pub async fn keep(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(asked): Body<KeptBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    if let Some(board) = handle.board() {
        still_open(&state, board)?;
    }
    match handle.shelf().keep(asked.version) {
        Answer::Ready(shown) => Ok(Json(json!({
            "version": shown.version,
            "since_ts": shown.picture.known.second() * MILLIS,
        }))),
        Answer::NotYet => Err(ApiError::what_if_moved(line::MOVED)),
        Answer::Gone => Err(ApiError::not_found()),
    }
}
