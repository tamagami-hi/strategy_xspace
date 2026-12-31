use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::{sessions, tables};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::jobs::STREAM_TICK;
use crate::http::limits::GuardedStream;
use crate::http::market_series::chain_at;
use crate::replay::candle_future::candle_future_series;
use crate::replay::candle_lines::candle_line_asked;
use crate::replay::candle_series::{candle_chain, candle_series};
use crate::replay::day::{ReplayDay, Watched};
use crate::replay::grid::MILLIS;
use crate::replay::iv::iv_asked;
use crate::replay::series::{asked_of, series_view};
use crate::replay::session::{Published, Through, held_already};
use crate::replay::vwap::vwap_asked;
use crate::replay::{Control, ControlError, Handle};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::clock::ClockError;
use ssp_core::market_table::minutes::Pricing;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

mod alerts;
mod book;
mod candle_lines;
mod candle_open;
pub(crate) mod iv;
mod leg_rules;
mod live_open;
mod margin;
mod open;
mod payoff;
mod run_day;
pub(crate) mod scanned;
mod vwap;

pub use alerts::{add_alert, edit_alert, list_alerts, remove_alert};
pub use book::{book_charges, import_book, place_order, read_book, undo_leg};
pub use leg_rules::{clear_leg_rules, set_leg_rules};
pub use margin::margin;
pub use open::{NewReplay, open};
pub use payoff::payoff;

const PING_EVERY: Duration = Duration::from_secs(15);
const FUTURE: &str = "future";
const NO_CHAIN: &str = "a stock's day has no option chain";
const NO_CHAIN_FILE: &str = "no chain file for this day";
const REACHED: &str = "a second of the day the replay has reached";
const MOST_STEP_SECONDS: u64 = 3_600;
const LAST_OF_A_SECOND: u64 = MILLIS - 1;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBody {
    pub action: String,
    pub ts: Option<u64>,
    pub speed: Option<u8>,
    pub seconds: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ChainAsked {
    pub ts: u64,
}

#[derive(Debug, Deserialize)]
pub struct SeriesAsked {
    pub of: String,
    pub strike_paise: Option<i64>,
    pub expiry: Option<String>,
}

pub(crate) fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the request is refused", vec![detail(path, problem)])
}

fn control_of(body: &ControlBody, step: u64) -> Result<Control, ApiError> {
    match body.action.as_str() {
        "play" => Ok(Control::Play),
        "pause" => Ok(Control::Pause),
        "seek" => {
            let ts = body.ts.ok_or_else(|| refused("ts", "needed to seek"))?;
            Ok(Control::Seek(ts / 1_000))
        }
        "speed" => {
            let speed = body
                .speed
                .ok_or_else(|| refused("speed", "1, 2, 5, 10, 30 or 60"))?;
            Ok(Control::Speed(speed))
        }
        "step" => {
            let seconds = body.seconds.unwrap_or(step);
            if !(1..=MOST_STEP_SECONDS).contains(&seconds) {
                return Err(refused("seconds", "a whole number from 1 to 3600"));
            }
            Ok(Control::Step(seconds as u32))
        }
        _ => Err(refused("action", "play, pause, seek, speed or step")),
    }
}

pub(crate) fn answered(error: ControlError) -> ApiError {
    match error {
        ControlError::Refused(problem) => refused("action", &problem),
        ControlError::Conflict(problem) => ApiError::conflict(problem),
        ControlError::MarketOpen(closes) => ApiError::market_open(closes),
        ControlError::LiveHasNoClock => ApiError::live_has_no_clock(),
        ControlError::Closed => ApiError::not_found(),
    }
}

pub(crate) fn session_of(
    state: &AppState,
    signed: &SignedIn,
    id: Uuid,
) -> Result<Arc<Handle>, ApiError> {
    let handle = state.replays.of(id, signed.user.id);
    handle.ok_or_else(ApiError::not_found)
}

pub(crate) fn day_refused(error: &ClockError) -> ApiError {
    match error {
        ClockError::OverBudget { bytes, budget } => ApiError::too_large(format!(
            "the day needs {bytes} bytes, more than a replay's {budget}"
        )),
        other => ApiError::internal(other),
    }
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    Ok(Json(handle.state().await.map_err(answered)?))
}

pub async fn chain(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<ChainAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let reached = handle.state().await.map_err(answered)?["ts"]
        .as_u64()
        .unwrap_or_default();
    if !(handle.first_second * MILLIS..=reached).contains(&asked.ts) {
        return Err(refused("ts", REACHED));
    }
    let Watched::Index(underlying) = handle.watched else {
        return Err(refused("ts", NO_CHAIN));
    };
    if let Some(ReplayDay::Candles(day)) = handle.day.upgrade() {
        let pool = state.pool()?;
        let rates = tables::risk_free_rates(pool);
        let rates = rates.await.map_err(ApiError::internal)?;
        let sessions = tables::sessions(pool).await.map_err(ApiError::internal)?;
        let pricing = Pricing {
            rates: &rates,
            sessions: &sessions,
        };
        let second = asked.ts / MILLIS;
        let chain = day
            .has_chain()
            .then(|| candle_chain(&day, underlying, second, pricing));
        let chain = chain.ok_or_else(|| refused("ts", NO_CHAIN_FILE))?;
        return chain.map(Json).ok_or_else(|| refused("ts", REACHED));
    }
    let by = asked.ts / MILLIS * MILLIS + LAST_OF_A_SECOND;
    Ok(Json(chain_at(&state, underlying, by).await?))
}

pub async fn series(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<SeriesAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let day = handle.day.upgrade().ok_or_else(ApiError::not_found)?;
    if let (ReplayDay::Chain(held), Watched::Index(underlying)) = (&day, &handle.watched)
        && let Some(of) = iv_asked(held, &asked.of, asked.strike_paise)
    {
        let of = of.map_err(|(path, problem)| refused(path, problem))?;
        return Ok(Json(
            iv::iv_series(&state, *underlying, held.date(), of).await?,
        ));
    }
    if let (ReplayDay::Chain(held), Watched::Index(underlying)) = (&day, &handle.watched)
        && let Some(of) = vwap_asked(held, &asked.of, asked.strike_paise)
    {
        let of = of.map_err(|(path, problem)| refused(path, problem))?;
        let date = held.date();
        return Ok(Json(
            vwap::vwap_series(&state, *underlying, date, of).await?,
        ));
    }
    if let ReplayDay::Candles(held) = &day
        && let Some(line) = candle_line_asked(held, &asked.of, asked.strike_paise)
    {
        let line = line.map_err(|(path, problem)| refused(path, problem))?;
        let held = Arc::clone(held);
        return Ok(Json(
            candle_lines::candle_line_series(&state, held, line).await?,
        ));
    }
    let names = matches!(
        (&day, asked.of.as_str()),
        (ReplayDay::Chain(_), "ce" | "pe") | (ReplayDay::Stock(_), "spot")
    );
    let read = tokio::task::spawn_blocking(move || match &day {
        ReplayDay::Chain(held) => asked_of(held, &asked.of, asked.strike_paise).map(|of| {
            let answer = series_view(held, &of);
            if names {
                iv::named(answer, &day, Some(&of))
            } else {
                answer
            }
        }),
        ReplayDay::Stock(held) => held.series(&asked.of).map(|answer| {
            if names {
                iv::named(answer, &day, None)
            } else {
                answer
            }
        }),
        ReplayDay::Candles(held) if asked.of == FUTURE => {
            candle_future_series(held, asked.expiry.as_deref())
        }
        ReplayDay::Candles(held) => candle_series(held, &asked.of, asked.strike_paise),
    });
    let answer = read.await.map_err(ApiError::internal)?;
    answer
        .map(Json)
        .map_err(|(path, problem)| refused(path, problem))
}

pub async fn control(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<ControlBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let control = control_of(&body, handle.day.step_seconds())?;
    let answer = handle.control(control).await.map_err(answered)?;
    Ok(Json(json!({ "state": answer })))
}

pub async fn close(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    session_of(&state, &signed, id)?;
    state.replays.close(id);
    Ok(StatusCode::NO_CONTENT)
}

fn sse(published: &Published) -> Option<Event> {
    let event = Event::default().event(published.event);
    event.json_data(&published.data).ok()
}

type Listener = mpsc::Sender<Result<Event, Infallible>>;

async fn caught_up(
    handle: &Handle,
    sender: &Listener,
    whole: Option<Value>,
    missed: u64,
) -> Option<u64> {
    let data = handle.state().await.ok()?;
    let levels = whole.map(|data| Published::told("levels", data));
    let kept = handle.history(missed);
    let history = Published::told("history", kept.history);
    let end = kept.end.map(|data| Published::told("end", data));
    let told = std::iter::once(Published::told("state", data))
        .chain(levels)
        .chain([history])
        .chain(end);
    for published in told {
        if let Some(event) = sse(&published)
            && sender.send(Ok(event)).await.is_err()
        {
            return None;
        }
    }
    Some(kept.sent)
}

async fn relay(state: AppState, signed: SignedIn, handle: Arc<Handle>, sender: Listener) {
    let Ok(pool) = state.pool().cloned() else {
        return;
    };
    let (mut heard, whole, levels) = handle.listen();
    let Some(history) = caught_up(&handle, &sender, whole, 0).await else {
        return;
    };
    let mut through = Through { levels, history };
    let mut tick = tokio::time::interval(STREAM_TICK);
    loop {
        tokio::select! {
            received = heard.recv() => match received {
                Ok(published) if held_already(&published, through) => {}
                Ok(published) => {
                    let Some(event) = sse(&published) else { continue };
                    if sender.send(Ok(event)).await.is_err() {
                        return;
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    let id = handle.id;
                    tracing::warn!("replay {id}: a listener missed {missed} events, sent again");
                    let (whole, levels) = handle.levels();
                    let Some(history) = caught_up(&handle, &sender, whole, missed).await else {
                        return;
                    };
                    through = Through { levels, history };
                }
                Err(RecvError::Closed) => return,
            },
            _ = tick.tick() => {
                if handle.is_closed() {
                    return;
                }
                let live = sessions::by_hash(&pool, &signed.session.id_hash).await;
                if !matches!(live, Ok(Some(session)) if session.live_at(state.clock.now())) {
                    return;
                }
            }
        }
    }
}

pub async fn stream(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Response, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let permit = state.limits.stream(&signed.session.id_hash)?;
    let (sender, receiver) = mpsc::channel(64);
    let task = tokio::spawn(relay(state, signed, handle, sender));
    let stream = GuardedStream::new(ReceiverStream::new(receiver), permit, task);
    let ping = Event::default().event("ping").data("{}");
    let alive = KeepAlive::new().interval(PING_EVERY).event(ping);
    Ok(Sse::new(stream).keep_alive(alive).into_response())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/replays.rs"]
mod tests;
