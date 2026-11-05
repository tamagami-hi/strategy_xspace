use axum::response::sse::Event;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{self, Receiver, Sender};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_stream::Stream;

const POLL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    pub buffer: usize,
    pub buffer_bytes: usize,
    pub page_bytes: usize,
    pub stall: Duration,
    pub per_token: usize,
    pub total: usize,
}

pub const STREAM_TARGETS: StreamSettings = StreamSettings {
    buffer: 1024,
    buffer_bytes: 1 << 20,
    page_bytes: 1 << 20,
    stall: Duration::from_secs(5),
    per_token: 4,
    total: 8,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consumer(pub String);

pub struct Streams {
    pub(crate) settings: StreamSettings,
    open: Mutex<HashMap<String, usize>>,
    closing: AtomicBool,
}

pub(crate) struct Ticket {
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

    pub(crate) fn admit(self: &Arc<Self>, token: &str) -> Option<Ticket> {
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

type Buffered = (Event, OwnedSemaphorePermit);

pub(crate) struct Events {
    receiver: Receiver<Buffered>,
    pub(crate) last: Arc<Mutex<Option<Event>>>,
    _ticket: Arc<Ticket>,
}

impl Stream for Events {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.receiver.poll_recv(cx) {
            Poll::Ready(Some((event, _room))) => Poll::Ready(Some(Ok(event))),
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

pub(crate) enum Stop {
    Slow,
    Gone,
    Closing,
}

pub(crate) struct Writer {
    sender: Sender<Buffered>,
    room: Arc<Semaphore>,
    pub(crate) streams: Arc<Streams>,
    previous_second: Option<u64>,
    resume_after: u64,
    _ticket: Arc<Ticket>,
}

impl Writer {
    fn room_for(&self, bytes: usize, deadline: Instant) -> Result<OwnedSemaphorePermit, Stop> {
        let wanted = bytes.clamp(1, self.streams.settings.buffer_bytes) as u32;
        loop {
            match Arc::clone(&self.room).try_acquire_many_owned(wanted) {
                Ok(room) => return Ok(room),
                Err(_) if self.sender.is_closed() => return Err(Stop::Gone),
                Err(_) if Instant::now() >= deadline => return Err(Stop::Slow),
                Err(_) => std::thread::sleep(POLL),
            }
        }
    }

    fn send(&self, text: String, event: Event) -> Result<(), Stop> {
        if self.streams.closing.load(Ordering::SeqCst) {
            return Err(Stop::Closing);
        }
        let deadline = Instant::now() + self.streams.settings.stall;
        let mut queued = (
            event.data(text.as_str()),
            self.room_for(text.len(), deadline)?,
        );
        loop {
            match self.sender.try_send(queued) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Closed(_)) => return Err(Stop::Gone),
                Err(TrySendError::Full(back)) => {
                    if Instant::now() >= deadline {
                        return Err(Stop::Slow);
                    }
                    queued = back;
                    std::thread::sleep(POLL);
                }
            }
        }
    }

    pub(crate) fn frame(&mut self, ts_ms: u64, data: &Value) -> Result<(), Stop> {
        let second = ts_ms / 1000;
        if let Some(previous) = self.previous_second
            && second > previous + 1
            && ts_ms > self.resume_after
        {
            let gap = json!({"from_ts": (previous + 1) * 1000, "to_ts": second * 1000 - 1});
            self.send(gap.to_string(), Event::default().event("gap"))?;
        }
        self.previous_second = Some(second);
        if ts_ms <= self.resume_after {
            return Ok(());
        }
        let event = Event::default().event("frame").id(ts_ms.to_string());
        self.send(data.to_string(), event)
    }
}

pub(crate) fn channel_of(
    streams: &Arc<Streams>,
    ticket: Ticket,
    resume_after: u64,
) -> (Writer, Events) {
    let (sender, receiver) = mpsc::channel(streams.settings.buffer);
    let ticket = Arc::new(ticket);
    let writer = Writer {
        sender,
        room: Arc::new(Semaphore::new(streams.settings.buffer_bytes)),
        streams: Arc::clone(streams),
        previous_second: None,
        resume_after,
        _ticket: Arc::clone(&ticket),
    };
    let events = Events {
        receiver,
        last: Arc::new(Mutex::new(None)),
        _ticket: ticket,
    };
    (writer, events)
}
