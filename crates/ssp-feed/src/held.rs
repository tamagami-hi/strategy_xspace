use crate::envelope::{Failure, Pairs, RequestId};
use crate::http::FeedState;
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{Query, Request, State};
use axum::http::Uri;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use http_body::{Frame, SizeHint};
use serde::Deserialize;
use ssp_core::feed::FeedError;
use ssp_core::feed::candles::CandleFrame;
use ssp_core::feed::time::parse_instant;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, ready};
use std::time::Instant;
use tokio::sync::OwnedSemaphorePermit;

const READER_BYTES: usize = 16 << 20;
const ROW_BYTES: usize = 512;
const FIELD_BYTES: usize = 64;
const DEPTH_BYTES: usize = 2_560;
const DAY_SECONDS: usize = 23_400;
const DAY_MS: usize = 86_400_000;
const POOL_SECURITY_DAYS: usize = 32;
const FRAME_BYTES: usize = 64 << 10;
const FILES_BYTES: usize = 32 << 20;

#[derive(Debug, Deserialize)]
struct Shape {
    #[serde(skip)]
    keys: usize,
    fields: Option<String>,
    timeframe: Option<String>,
    source: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

impl Shape {
    fn securities(&self) -> usize {
        self.keys
    }

    fn span_ms(&self) -> usize {
        let instant = |text: &Option<String>| parse_instant(text.as_deref()?).ok();
        instant(&self.from)
            .zip(instant(&self.to))
            .map_or(0, |(from, to)| to.saturating_sub(from) as usize)
    }

    fn row_bytes(&self) -> usize {
        let names = self.fields.as_deref().unwrap_or_default().split(',');
        names.fold(ROW_BYTES, |bytes, name| {
            bytes + FIELD_BYTES + if name == "depth" { DEPTH_BYTES } else { 0 }
        })
    }

    fn seconds_bytes(&self) -> usize {
        let seconds = (self.span_ms() / 1000 + 1).min(DAY_SECONDS);
        let rows = self.securities().saturating_mul(seconds);
        READER_BYTES.max(rows.saturating_mul(self.row_bytes()))
    }

    fn candles_bytes(&self) -> usize {
        if self.source.as_deref() != Some("derived") {
            return FILES_BYTES;
        }
        let frame = self.timeframe.as_deref().map(CandleFrame::parse);
        let Some(Ok(frame)) = frame else {
            return READER_BYTES;
        };
        let days = (self.span_ms() / DAY_MS + 1).min(frame.span_days.max(1) as usize);
        if self.securities().saturating_mul(days) > POOL_SECURITY_DAYS {
            return usize::MAX;
        }
        READER_BYTES
    }
}

pub fn weight_of(uri: &Uri) -> usize {
    let keys = Query::<Pairs>::try_from_uri(uri).map(|query| {
        let named = query.0.into_iter().filter(|(name, _)| name == "key");
        named.count()
    });
    let shape = Query::<Shape>::try_from_uri(uri)
        .map(|query| query.0)
        .and_then(|shape| {
            Ok(Shape {
                keys: keys?,
                ..shape
            })
        });
    match (uri.path(), shape) {
        ("/seconds" | "/candles" | "/chain" | "/snapshot", Err(_)) => usize::MAX,
        ("/seconds", Ok(shape)) => shape.seconds_bytes(),
        ("/candles", Ok(shape)) => shape.candles_bytes(),
        ("/chain", Ok(shape)) if shape.source.as_deref() == Some("candles") => FILES_BYTES,
        ("/chain" | "/snapshot", Ok(_)) => READER_BYTES,
        ("/instruments", _) => READER_BYTES,
        _ => 0,
    }
}

#[derive(Debug, Clone)]
pub struct Reading {
    client_left: Arc<AtomicBool>,
    until: Instant,
}

impl Reading {
    pub fn is_over(&self) -> bool {
        self.client_left.load(Ordering::Relaxed) || Instant::now() >= self.until
    }
}

struct Leaving(Arc<AtomicBool>);

impl Drop for Leaving {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct Held {
    body: Body,
    left: Bytes,
    _lane: Option<OwnedSemaphorePermit>,
}

impl HttpBody for Held {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let this = self.get_mut();
        if this.left.is_empty() {
            let frame = ready!(Pin::new(&mut this.body).poll_frame(cx));
            match frame.map(|frame| frame.map(Frame::into_data)) {
                Some(Ok(Ok(bytes))) => this.left = bytes,
                Some(Ok(Err(trailers))) => return Poll::Ready(Some(Ok(trailers))),
                Some(Err(error)) => return Poll::Ready(Some(Err(error))),
                None => return Poll::Ready(None),
            }
        }
        let frame = this.left.split_to(this.left.len().min(FRAME_BYTES));
        Poll::Ready(Some(Ok(Frame::data(frame))))
    }

    fn is_end_stream(&self) -> bool {
        self.left.is_empty() && self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        let hint = self.body.size_hint();
        let left = self.left.len() as u64;
        hint.exact()
            .map_or(hint, |bytes| SizeHint::with_exact(bytes + left))
    }
}

pub async fn held(State(state): State<FeedState>, mut request: Request, next: Next) -> Response {
    let id = request.extensions().get::<RequestId>().cloned();
    let id = id.unwrap_or_else(RequestId::fresh);
    let Some(hold) = state.limits.hold(weight_of(request.uri())).await else {
        return Failure::rate_limited(&id).into_response();
    };
    let client_left = Arc::new(AtomicBool::default());
    let _leaving = Leaving(Arc::clone(&client_left));
    request.extensions_mut().insert(Reading {
        client_left,
        until: Instant::now() + state.limits.page_time(),
    });
    let serving = tokio::spawn(async move {
        let response = next.run(request).await;
        response.map(|body| {
            let bytes = body.size_hint().exact().map(usize::try_from);
            let _lane = hold.sending(bytes.and_then(Result::ok).unwrap_or(usize::MAX));
            Body::new(Held {
                body,
                left: Bytes::new(),
                _lane,
            })
        })
    });
    serving.await.unwrap_or_else(|error| {
        Failure::of(&FeedError::Internal(error.to_string()), &id).into_response()
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/held.rs"]
mod tests;
