use crate::envelope::{Failure, RequestId};
use crate::format::Table;
use crate::http::FeedState;
use crate::routes::{addresses, asked_of, read_table, resolved};
use crate::routes_chain::chain_json;
use axum::Extension;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::layout::Underlying;
use ssp_core::feed::address::Origin;
use ssp_core::feed::chain::{ChainWalk, Strikes};
use ssp_core::feed::series::{Asked, Range};
use ssp_core::feed::time::parse_instant;
use ssp_core::feed::{Feed, FeedError};
use std::collections::HashMap;
use std::convert::Infallible;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{self, Receiver, Sender};
use tokio_stream::Stream;

const SECURITIES: usize = 50;
const WINDOW_MS: u64 = 3_600_000;
const POLL: Duration = Duration::from_millis(5);
const LAST_EVENT_ID: &str = "last-event-id";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    pub buffer: usize,
    pub stall: Duration,
    pub per_token: usize,
    pub total: usize,
}

pub const STREAM_TARGETS: StreamSettings = StreamSettings {
    buffer: 1024,
    stall: Duration::from_secs(5),
    per_token: 4,
    total: 16,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consumer(pub String);

pub struct Streams {
    settings: StreamSettings,
    open: Mutex<HashMap<String, usize>>,
    closing: AtomicBool,
}

struct Ticket {
    streams: Arc<Streams>,
    token: String,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        let mut open = self
            .streams
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.token) {
            *count -= 1;
        }
    }
}

impl Streams {
    pub fn new(settings: StreamSettings) -> Arc<Self> {
        Arc::new(Self {
            settings,
            open: Mutex::new(HashMap::new()),
            closing: AtomicBool::new(false),
        })
    }

    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    fn admit(self: &Arc<Self>, token: &str) -> Option<Ticket> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let total: usize = open.values().sum();
        let mine = open.get(token).copied().unwrap_or(0);
        if total >= self.settings.total || mine >= self.settings.per_token {
            return None;
        }
        open.insert(token.to_string(), mine + 1);
        Some(Ticket {
            streams: Arc::clone(self),
            token: token.to_string(),
        })
    }
}

struct Events {
    receiver: Receiver<Event>,
    last: Arc<Mutex<Option<Event>>>,
    _ticket: Ticket,
}

impl Stream for Events {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.receiver.poll_recv(cx) {
            Poll::Ready(Some(event)) => Poll::Ready(Some(Ok(event))),
            Poll::Ready(None) => {
                let last = self
                    .last
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                Poll::Ready(last.map(Ok))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

enum Stop {
    Slow,
    Gone,
    Closing,
}

struct Writer {
    sender: Sender<Event>,
    streams: Arc<Streams>,
    previous_second: Option<u64>,
    resume_after: u64,
}

impl Writer {
    fn send(&self, event: Event) -> Result<(), Stop> {
        if self.streams.closing.load(Ordering::SeqCst) {
            return Err(Stop::Closing);
        }
        let deadline = Instant::now() + self.streams.settings.stall;
        let mut event = event;
        loop {
            match self.sender.try_send(event) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Closed(_)) => return Err(Stop::Gone),
                Err(TrySendError::Full(back)) => {
                    if Instant::now() >= deadline {
                        return Err(Stop::Slow);
                    }
                    event = back;
                    std::thread::sleep(POLL);
                }
            }
        }
    }

    fn frame(&mut self, ts_ms: u64, data: &Value) -> Result<(), Stop> {
        let second = ts_ms / 1000;
        if let Some(previous) = self.previous_second
            && second > previous + 1
            && ts_ms > self.resume_after
        {
            let gap = json!({"from_ts": (previous + 1) * 1000, "to_ts": second * 1000 - 1});
            self.send(Event::default().event("gap").data(gap.to_string()))?;
        }
        self.previous_second = Some(second);
        if ts_ms <= self.resume_after {
            return Ok(());
        }
        let event = Event::default()
            .event("frame")
            .id(ts_ms.to_string())
            .data(data.to_string());
        self.send(event)
    }
}

fn windows(from_ms: u64, to_ms: u64) -> impl Iterator<Item = (u64, u64)> {
    (from_ms..=to_ms)
        .step_by(WINDOW_MS as usize)
        .map(move |start| (start, (start + WINDOW_MS - 1).min(to_ms)))
}

fn write_keys(
    feed: &Feed,
    asked: &[Asked],
    names: &[String],
    range: Range,
    writer: &mut Writer,
) -> Result<(), Result<Stop, FeedError>> {
    for (from_ms, to_ms) in windows(range.from_ms, range.to_ms) {
        let window = Range {
            from_ms,
            to_ms,
            ..range
        };
        let read = feed.read(asked, window).map_err(Err)?;
        let table: Table = read_table(read, asked, names);
        let mut at = 0;
        while at < table.rows.len() {
            let ts_ms = table.rows[at].ts_ms;
            let end = table.rows[at..].partition_point(|row| row.ts_ms == ts_ms) + at;
            let group = Table {
                time_column: table.time_column,
                columns: table.columns.clone(),
                rows: table.rows[at..end].to_vec(),
            };
            let data = json!({"ts": ts_ms, "rows": group.json_rows()});
            writer.frame(ts_ms, &data).map_err(Ok)?;
            at = end;
        }
    }
    Ok(())
}

fn end_of(outcome: Result<(), Result<Stop, FeedError>>) -> Option<Event> {
    let end = |reason: &str| {
        Some(
            Event::default()
                .event("end")
                .data(json!({"reason": reason}).to_string()),
        )
    };
    let refusal = |code: &str, message: String| {
        Some(
            Event::default()
                .event("error")
                .data(json!({"code": code, "message": message}).to_string()),
        )
    };
    match outcome {
        Ok(()) => end("range"),
        Err(Ok(Stop::Closing)) => end("shutdown"),
        Err(Ok(Stop::Gone)) => None,
        Err(Ok(Stop::Slow)) => refusal(
            "too_slow",
            "the consumer fell behind its buffer".to_string(),
        ),
        Err(Err(error)) => refusal(error.code(), error.to_string()),
    }
}

#[derive(Debug, Deserialize)]
pub struct StreamParams {
    security_id: Option<String>,
    key: Option<String>,
    fields: Option<String>,
    underlying: Option<String>,
    strikes: Option<String>,
    from: String,
    to: String,
    origin: Option<String>,
    allow_untrusted: Option<String>,
}

enum Plan {
    Keys(Vec<Asked>, Vec<String>),
    Chain(Underlying, Strikes),
}

fn plan_of(state: &FeedState, query: &StreamParams) -> Result<Plan, FeedError> {
    let given = addresses(query.security_id.as_deref(), query.key.as_deref());
    match (&query.underlying, given.is_empty()) {
        (Some(name), true) => {
            let underlying = Underlying::from_name(name)
                .ok_or_else(|| FeedError::BadRequest(format!("{name} is not an underlying")))?;
            let strikes = Strikes::parse(query.strikes.as_deref().unwrap_or("all"))?;
            Ok(Plan::Chain(underlying, strikes))
        }
        (None, false) => {
            let instruments = resolved(state, &given, query.origin.as_deref(), SECURITIES)?;
            let (asked, names) = asked_of(instruments, query.fields.as_deref())?;
            Ok(Plan::Keys(asked, names))
        }
        _ => Err(FeedError::BadRequest(
            "a stream takes either securities with fields or an underlying".to_string(),
        )),
    }
}

fn resume_after(headers: &HeaderMap) -> Result<u64, FeedError> {
    headers
        .get(LAST_EVENT_ID)
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|text| text.parse().ok())
                .ok_or_else(|| FeedError::BadRequest("Last-Event-ID is no event".to_string()))
        })
        .transpose()
        .map(Option::unwrap_or_default)
}

pub async fn stream(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Extension(Consumer(name)): Extension<Consumer>,
    headers: HeaderMap,
    Query(query): Query<StreamParams>,
) -> Response {
    let opened = async {
        let plan = plan_of(&state, &query)?;
        let range = Range {
            from_ms: parse_instant(&query.from)?,
            to_ms: parse_instant(&query.to)?,
            allow_untrusted: query.allow_untrusted.as_deref() == Some("1"),
        };
        let resume = resume_after(&headers)?;
        let feed = state.feed()?;
        let checked = Arc::clone(&feed);
        let origins: Vec<Origin> = match &plan {
            Plan::Keys(asked, _) => asked.iter().map(|one| one.origin).collect(),
            Plan::Chain(underlying, _) => vec![Origin::Chain(*underlying)],
        };
        crate::http::blocking(move || checked.check_range(&origins, range)).await?;
        Ok::<_, FeedError>((plan, range, resume, feed))
    };
    let (plan, range, resume, feed) = match opened.await {
        Ok(opened) => opened,
        Err(error) => return Failure::of(&error, &id).into_response(),
    };
    let Some(ticket) = state.streams.admit(&name) else {
        let mut failure = Failure::rate_limited(&id);
        failure.status = StatusCode::TOO_MANY_REQUESTS;
        failure.code = "too_many_streams";
        failure.message = "too many open streams".to_string();
        return failure.into_response();
    };
    let (sender, receiver) = mpsc::channel(state.streams.settings.buffer);
    let last = Arc::new(Mutex::new(None));
    let mut writer = Writer {
        sender,
        streams: Arc::clone(&state.streams),
        previous_second: None,
        resume_after: resume,
    };
    let closing = Arc::clone(&last);
    tokio::task::spawn_blocking(move || {
        let outcome = match plan {
            Plan::Keys(asked, names) => write_keys(&feed, &asked, &names, range, &mut writer),
            Plan::Chain(underlying, strikes) => {
                let walk = ChainWalk {
                    underlying,
                    strikes,
                    range,
                };
                let mut stopped = None;
                let walked = feed.walk_chain(&walk, &mut |chain| match writer
                    .frame(chain.ts_ms, &chain_json(&chain))
                {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(stop) => {
                        stopped = Some(stop);
                        ControlFlow::Break(())
                    }
                });
                match (stopped, walked) {
                    (Some(stop), _) => Err(Ok(stop)),
                    (None, Err(error)) => Err(Err(error)),
                    (None, Ok(())) => Ok(()),
                }
            }
        };
        *closing.lock().unwrap_or_else(PoisonError::into_inner) = end_of(outcome);
    });
    Sse::new(Events {
        receiver,
        last,
        _ticket: ticket,
    })
    .into_response()
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/stream.rs"]
mod tests;
