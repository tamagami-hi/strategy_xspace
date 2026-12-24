use crate::auth::cookie::session_value;
use crate::auth::session::{Authentication, Changing, SignedIn};
use crate::http::AppState;
use crate::http::error::ApiError;
use axum::extract::{FromRequestParts, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::task::{Context, Poll};
use time::OffsetDateTime;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinHandle;
use tokio_stream::Stream;

pub mod admission;
pub(crate) mod refusals;

const REQUEST_NANOS: u128 = 50_000_000;
const BURST_NANOS: u128 = 40 * REQUEST_NANOS;
const STREAMS: usize = 16;

struct Bucket {
    credit: u128,
    updated: OffsetDateTime,
    expires: OffsetDateTime,
}

#[derive(Default)]
pub struct Limits {
    requests: Mutex<HashMap<Vec<u8>, Bucket>>,
    streams: Mutex<HashMap<Vec<u8>, Weak<Semaphore>>>,
    pub(crate) refusals: refusals::Refusals,
}

impl Limits {
    pub(crate) fn request(&self, signed: &SignedIn, now: OffsetDateTime) -> Result<(), ApiError> {
        let mut buckets = self.requests.lock().map_err(ApiError::internal)?;
        buckets.retain(|_, bucket| now < bucket.expires);
        let bucket = buckets
            .entry(signed.session.id_hash.clone())
            .or_insert(Bucket {
                credit: BURST_NANOS,
                updated: now,
                expires: signed.session.expires_at,
            });
        let elapsed = u128::try_from((now - bucket.updated).whole_nanoseconds()).unwrap_or(0);
        bucket.credit = bucket.credit.saturating_add(elapsed).min(BURST_NANOS);
        bucket.updated = bucket.updated.max(now);
        if bucket.credit < REQUEST_NANOS {
            return Err(ApiError::rate_limited(
                "this session has reached 20 requests a second with a burst of 40",
                1,
            ));
        }
        bucket.credit -= REQUEST_NANOS;
        Ok(())
    }

    pub(crate) fn stream(&self, session: &[u8]) -> Result<OwnedSemaphorePermit, ApiError> {
        let mut streams = self.streams.lock().map_err(ApiError::internal)?;
        streams.retain(|_, slots| slots.strong_count() > 0);
        let slots = streams
            .get(session)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                let slots = Arc::new(Semaphore::new(STREAMS));
                streams.insert(session.to_vec(), Arc::downgrade(&slots));
                slots
            });
        slots.try_acquire_owned().map_err(|_| {
            ApiError::rate_limited("this session already has 16 open event streams", 1)
        })
    }
}

pub async fn requests(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if state.db.is_none() || session_value(request.headers()).is_none() {
        return next.run(request).await;
    }
    let (mut parts, body) = request.into_parts();
    let authenticated = Changing::from_request_parts(&mut parts, &state)
        .await
        .map(|Changing(signed)| signed);
    if let Ok(signed) = &authenticated
        && let Err(error) = state.limits.request(signed, state.clock.now())
    {
        return error.into_response();
    }
    parts.extensions.insert(Authentication(authenticated));
    next.run(Request::from_parts(parts, body)).await
}

pub(crate) struct GuardedStream<S> {
    stream: S,
    permit: Option<OwnedSemaphorePermit>,
    task: JoinHandle<()>,
}

impl<S> GuardedStream<S> {
    pub(crate) fn new(stream: S, permit: OwnedSemaphorePermit, task: JoinHandle<()>) -> Self {
        Self {
            stream,
            permit: Some(permit),
            task,
        }
    }
}

impl<S: Stream + Unpin> Stream for GuardedStream<S> {
    type Item = S::Item;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let next = Pin::new(&mut this.stream).poll_next(cx);
        if matches!(next, Poll::Ready(None)) {
            this.permit.take();
        }
        next
    }
}

impl<S> Drop for GuardedStream<S> {
    fn drop(&mut self) {
        self.task.abort();
    }
}
