use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::{sessions, settings};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::jobs::STREAM_TICK;
use crate::http::limits::GuardedStream;
use crate::http::market_series::chain_at;
use crate::jobs::transcode::parse_date;
use crate::replay::attach::{
    AttachBody, Opening, archived_dates, attached_of, columns_of, named_vix_of, prior_of, trusted,
    vix_of, warm_of,
};
use crate::replay::attached::Attached;
use crate::replay::grid::MILLIS;
use crate::replay::series::{asked_of, series_view};
use crate::replay::session::Published;
use crate::replay::{Control, ControlError, Handle, NewSession, open_day};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::clock::ClockError;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

const PING_EVERY: Duration = Duration::from_secs(15);
const MOST_STEP_SECONDS: u64 = 3_600;
const LAST_OF_A_SECOND: u64 = MILLIS - 1;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewReplay {
    pub date: String,
    pub underlying: String,
    pub strategy: Option<AttachBody>,
}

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
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the request is refused", vec![detail(path, problem)])
}

fn control_of(body: &ControlBody) -> Result<Control, ApiError> {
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
            let seconds = body.seconds.unwrap_or(1);
            if !(1..=MOST_STEP_SECONDS).contains(&seconds) {
                return Err(refused("seconds", "a whole number from 1 to 3600"));
            }
            Ok(Control::Step(seconds as u32))
        }
        _ => Err(refused("action", "play, pause, seek, speed or step")),
    }
}

fn answered(error: ControlError) -> ApiError {
    match error {
        ControlError::Refused(problem) => refused("action", &problem),
        ControlError::Conflict(problem) => ApiError::conflict(problem),
        ControlError::MarketOpen(closes) => ApiError::market_open(closes),
        ControlError::Closed => ApiError::not_found(),
    }
}

fn session_of(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<Arc<Handle>, ApiError> {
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

type DayOpened = (Option<DayColumns>, Option<Attached>);

fn day_with(opening: &Opening<'_>, attached: Option<Attached>) -> Result<DayOpened, ApiError> {
    if attached.is_some() {
        trusted(opening)?;
    }
    let columns = attached.as_ref().map_or_else(
        || vec![Column::Price(PriceField::Ltp)],
        |attached| columns_of(&attached.document),
    );
    let (sources, cache) = (opening.sources, opening.cache.clone());
    let day = open_day(sources, cache, opening.underlying, opening.date, columns);
    let day = day.map_err(|error| day_refused(&error))?;
    let day = day.filter(|day| !day.is_empty());
    let Some(mut attached) = attached else {
        return Ok((day, None));
    };
    attached.archived_dates = archived_dates(opening)?;
    attached.prior_range = prior_of(opening, &attached)?;
    attached.vix = vix_of(opening, &attached.document);
    attached.named_vix = named_vix_of(opening, &attached.document);
    attached.warm = warm_of(opening, &attached)?;
    Ok((day, Some(attached)))
}

async fn most_replays(state: &AppState) -> Result<usize, ApiError> {
    let rows = settings::snapshot(state.pool()?).await?;
    let row = rows.iter().find(|row| row.key == settings::MAX_REPLAYS);
    let most = row.and_then(|row| row.value.0.as_u64());
    let most = most.filter(|most| *most >= 1);
    let most = most.ok_or_else(|| ApiError::unconfigured("max_replays_per_user is not set"))?;
    Ok(most as usize)
}

pub async fn open(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<NewReplay>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let date = parse_date(&body.date).ok_or_else(|| refused("date", "not a date"))?;
    let sources = state
        .sources
        .clone()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let underlying = Underlying::from_name(&body.underlying).ok_or_else(ApiError::not_found)?;
    let most = most_replays(&state).await?;
    let attached = match &body.strategy {
        Some(asked) => Some(attached_of(&state, &signed, asked, underlying, date).await?),
        None => None,
    };
    let cache = state.cache_dir.clone();
    let registry = state.catalogues.registry().unwrap_or_default();
    let reading = registry.clone();
    let opened_day = tokio::task::spawn_blocking(move || {
        let opening = Opening {
            sources: &sources,
            cache,
            underlying,
            date,
            registry: &reading,
        };
        day_with(&opening, attached)
    })
    .await
    .map_err(ApiError::internal)??;
    let (day, attached) = opened_day;
    let day = day.ok_or_else(ApiError::not_found)?;
    let opened = state.replays.open(NewSession {
        owner: signed.user.id,
        most,
        underlying,
        day,
        registry,
        clock: state.clock.clone(),
        attached,
    });
    let opened = opened.map_err(|_| {
        ApiError::limit_reached("the replays open hold all the memory set aside for them")
    })?;
    let mut answer = json!({
        "replay_id": opened.handle.id,
        "grid": opened.grid,
        "chain": opened.chain,
    });
    if let Some(closed) = opened.closed.first() {
        answer["closed_replay_id"] = json!(closed);
    }
    Ok((StatusCode::CREATED, Json(answer)))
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
        return Err(refused("ts", "a second of the day the replay has reached"));
    }
    let by = asked.ts / MILLIS * MILLIS + LAST_OF_A_SECOND;
    Ok(Json(chain_at(&state, handle.underlying, by).await?))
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
    let read = tokio::task::spawn_blocking(move || {
        asked_of(&day, &asked.of, asked.strike_paise).map(|of| series_view(&day, &of))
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
    let control = control_of(&body)?;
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

async fn relay(
    state: AppState,
    signed: SignedIn,
    handle: Arc<Handle>,
    sender: mpsc::Sender<Result<Event, Infallible>>,
) {
    let Ok(pool) = state.pool().cloned() else {
        return;
    };
    let mut heard = handle.subscribe();
    let Ok(data) = handle.state().await else {
        return;
    };
    let first = Published {
        event: "state",
        data,
    };
    if let Some(event) = sse(&first)
        && sender.send(Ok(event)).await.is_err()
    {
        return;
    }
    let mut tick = tokio::time::interval(STREAM_TICK);
    loop {
        tokio::select! {
            received = heard.recv() => match received {
                Ok(published) => {
                    let Some(event) = sse(&published) else { continue };
                    if sender.send(Ok(event)).await.is_err() {
                        return;
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    tracing::warn!("replay {}: a listener missed {missed} events", handle.id);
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
