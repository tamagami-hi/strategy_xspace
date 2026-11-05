use crate::envelope::{Failure, RequestId};
use crate::http::FeedState;
use crate::routes::addresses;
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
use ssp_core::view::bars::Timeframe;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::sync::OwnedSemaphorePermit;

const READER_BYTES: usize = 16 << 20;
const ROW_BYTES: usize = 512;
const FIELD_BYTES: usize = 64;
const DEPTH_BYTES: usize = 2_560;
const CANDLE_BYTES: usize = 640;
const DAY_SECONDS: usize = 23_400;
const DAY_MS: usize = 86_400_000;

#[derive(Debug, Default, Deserialize)]
struct Shape {
    security_id: Option<String>,
    key: Option<String>,
    fields: Option<String>,
    timeframe: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

impl Shape {
    fn securities(&self) -> usize {
        addresses(self.security_id.as_deref(), self.key.as_deref()).len()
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
        let frame = self.timeframe.as_deref().map(CandleFrame::parse);
        let Some(Ok(frame)) = frame else {
            return READER_BYTES;
        };
        let per_day = match frame.timeframe {
            Timeframe::Session => 1,
            Timeframe::Minutes(minutes) => DAY_SECONDS / (60 * usize::from(minutes.get())) + 1,
        };
        let days = (self.span_ms() / DAY_MS + 1).min(frame.span_days.max(1) as usize);
        let rows = self.securities().saturating_mul(days * per_day);
        READER_BYTES.max(rows.saturating_mul(CANDLE_BYTES))
    }
}

pub fn weight_of(uri: &Uri) -> usize {
    let shape =
        Query::<Shape>::try_from_uri(uri).map_or_else(|_| Shape::default(), |query| query.0);
    match uri.path() {
        "/seconds" => shape.seconds_bytes(),
        "/candles" => shape.candles_bytes(),
        "/chain" | "/snapshot" => READER_BYTES,
        _ => 0,
    }
}

struct Held {
    body: Body,
    _lane: Option<OwnedSemaphorePermit>,
}

impl HttpBody for Held {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut self.get_mut().body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

pub async fn held(State(state): State<FeedState>, request: Request, next: Next) -> Response {
    let id = request.extensions().get::<RequestId>().cloned();
    let id = id.unwrap_or_else(RequestId::fresh);
    let Some(hold) = state.limits.hold(weight_of(request.uri())).await else {
        return Failure::rate_limited(&id).into_response();
    };
    let serving = tokio::spawn(async move {
        let response = next.run(request).await;
        response.map(|body| {
            let bytes = body.size_hint().exact().map(usize::try_from);
            let _lane = hold.sending(bytes.and_then(Result::ok).unwrap_or(usize::MAX));
            Body::new(Held { body, _lane })
        })
    });
    serving.await.unwrap_or_else(|error| {
        Failure::of(&FeedError::Internal(error.to_string()), &id).into_response()
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/held.rs"]
mod tests;
