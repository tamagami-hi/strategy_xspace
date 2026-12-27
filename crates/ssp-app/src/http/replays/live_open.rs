use super::open::{NewReplay, most_replays};
use super::refused;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::what_if;
use crate::live::desk::{NotTurnedOn, index_exchange};
use crate::live::standing::State as Standing;
use crate::replay::Handle;
use crate::replay::day::ReplayDay;
use crate::replay::grid::MILLIS;
use crate::replay::live::board::Board;
use crate::replay::live::boards::Prices;
use crate::replay::live::record::Record;
use axum::Json;
use axum::http::StatusCode;
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::Underlying;
use ssp_core::whatif::spot::MINUTE;
use std::sync::Arc;
use std::time::Duration;
use time::{Date, OffsetDateTime};

const LIVE: &str = "live";
const NO_STRATEGY: &str = "the running day follows the market and takes no strategy";
const NO_RUN: &str = "the running day is no run's day";
const AN_INDEX: &str = "an index with an option chain";
const FIRST_READ_WITHIN: Duration = Duration::from_secs(15);
const BETWEEN_LOOKS: Duration = Duration::from_millis(100);

pub(super) fn is_live(body: &NewReplay) -> bool {
    body.source.as_deref() == Some(LIVE)
}

fn unix(now: OffsetDateTime) -> u64 {
    now.unix_timestamp().try_into().unwrap_or_default()
}

fn asked(body: &NewReplay) -> Result<Underlying, ApiError> {
    if body.strategy.is_some() {
        return Err(refused("strategy", NO_STRATEGY));
    }
    if body.run_id.is_some() {
        return Err(refused("run_id", NO_RUN));
    }
    let underlying = Underlying::from_name(&body.underlying);
    let underlying = underlying.filter(|underlying| index_exchange(*underlying).is_some());
    underlying.ok_or_else(|| refused("underlying", AN_INDEX))
}

fn turned_on(state: &AppState, underlying: Underlying) -> Result<(), ApiError> {
    let standing = state.live.standing().state;
    let is_held = || state.live.day(underlying).is_some();
    match standing {
        Standing::Live => state.live.turn_on(underlying).map_err(|why| match why {
            NotTurnedOn::NotOpen(state) => ApiError::live_not_open(state.name()),
            NotTurnedOn::NotAnIndex => refused("underlying", AN_INDEX),
        }),
        Standing::Stopped | Standing::Waiting if is_held() => Ok(()),
        other => Err(ApiError::live_not_open(other.name())),
    }
}

async fn first_read(board: &Board, now: OffsetDateTime) {
    let has_a_minute = unix(now) >= board.hours.open + MINUTE;
    let looks = FIRST_READ_WITHIN.as_millis() / BETWEEN_LOOKS.as_millis();
    for _ in 0..looks {
        if !has_a_minute || board.candles().is_some() {
            return;
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}

async fn answer(state: &AppState, handle: &Handle, board: &Board) -> Result<Value, ApiError> {
    let hours = board.hours;
    let day = board.candles().map(ReplayDay::Candles);
    let is_over = unix(state.clock.now()) >= hours.close;
    Ok(json!({
        "replay_id": handle.id,
        "grid": {
            "first_ts": hours.open * MILLIS,
            "last_ts": hours.close * MILLIS,
            "seconds": hours.close - hours.open,
            "gaps": [],
            "step_seconds": MINUTE,
        },
        "chain": day.map(|day| day.chain_view()),
        "source": LIVE,
        "live": {"snapshot": is_over, "what_if": what_if::standing(state, handle).await?},
    }))
}

async fn running_board(
    state: &AppState,
    (underlying, date): (Underlying, Date),
) -> Result<Arc<Board>, ApiError> {
    let now = state.clock.now();
    if date != now.to_offset(IST).date() {
        return Err(ApiError::live_not_open(Standing::Closed.name()));
    }
    turned_on(state, underlying)?;
    let on = (state.pool()?, &state.live);
    let board = state.boards.on(on, (underlying, date)).await;
    let board = board.map_err(ApiError::internal)?;
    let board = board.filter(|board| unix(now) < board.hours.close);
    let board = board.ok_or_else(|| ApiError::live_not_open(Standing::Closed.name()))?;
    first_read(&board, now).await;
    Ok(board)
}

async fn snapshot_board(state: &AppState, record: &Record) -> Result<Arc<Board>, ApiError> {
    let prices = Prices {
        running: state.live.running().cloned(),
        archive: state.sources.as_ref().map(|held| held.archive.clone()),
        now: unix(state.clock.now()),
    };
    let on = (state.pool()?, &state.live);
    let board = state.boards.on_a_snapshot(on, record, prices).await;
    let board = board.map_err(ApiError::internal)?;
    board.ok_or_else(|| ApiError::live_not_open(Standing::Closed.name()))
}

pub(super) async fn open_live(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    date: Date,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let underlying = asked(body)?;
    let owner = signed.user.id;
    if let Some(handle) = state.replays.live_of(owner, (underlying, date))
        && let Some(board) = handle.board()
    {
        handle.touch(state.clock.now());
        let answer = answer(state, &handle, board).await?;
        return Ok((StatusCode::OK, Json(answer)));
    }
    let (board, stands_at) = match running_board(state, (underlying, date)).await {
        Ok(board) => (board, None),
        Err(refused) => {
            let record = state.boards.snapshot(underlying, date).ok_or(refused)?;
            (snapshot_board(state, &record).await?, Some(record.last))
        }
    };
    let most = most_replays(state).await?;
    let with = (Arc::clone(&state.boards), Arc::clone(&state.clock));
    let on = (Arc::clone(&board), stands_at);
    let opened = state.replays.open_live((owner, most), on, with);
    let (handle, closed) = opened.map_err(|_| {
        ApiError::limit_reached("the replays open hold all the memory set aside for them")
    })?;
    if stands_at.is_some()
        && let Err(why) = what_if::draw_again(state, &handle, &board).await
    {
        state.replays.close(handle.id);
        return Err(why);
    }
    let mut answer = answer(state, &handle, &board).await?;
    if let Some(closed) = closed.first() {
        answer["closed_replay_id"] = json!(closed);
    }
    Ok((StatusCode::CREATED, Json(answer)))
}
