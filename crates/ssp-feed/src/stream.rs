use crate::envelope::{Failure, Params, RequestId};
use crate::format::Table;
use crate::http::FeedState;
use crate::routes::{addresses, asked_of, read_table, resolved};
use crate::routes_chain::chain_json;
use crate::stream_channel::{Consumer, Stop, Writer, channel_of};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use ssp_core::archive::layout::Underlying;
use ssp_core::feed::address::Origin;
use ssp_core::feed::chain::{ChainWalk, Strikes};
use ssp_core::feed::page::{Page, Position};
use ssp_core::feed::series::{Asked, Range, Read};
use ssp_core::feed::time::parse_instant;
use ssp_core::feed::{Feed, FeedError};
use std::ops::ControlFlow;
use std::sync::{Arc, PoisonError};

const SECURITIES: usize = 50;
const LAST_EVENT_ID: &str = "last-event-id";

fn whole_seconds(read: &mut Read) -> Option<Position> {
    read.next?;
    let last = read.rows.last()?.timestamp_ms;
    read.rows.retain(|row| row.timestamp_ms < last);
    read.rows.last().map(|row| Position {
        timestamp_ms: row.timestamp_ms,
        instrument: usize::MAX,
    })
}

fn write_keys(
    feed: &Feed,
    asked: &[Asked],
    names: &[String],
    range: Range,
    writer: &mut Writer,
) -> Result<(), Result<Stop, FeedError>> {
    let second: usize = asked.iter().map(Asked::row_bytes).sum();
    let bytes = writer.streams.settings.page_bytes.max(2 * second);
    let mut after = None;
    loop {
        let page = Page {
            after,
            rows: usize::MAX,
            bytes,
        };
        let mut read = feed.read_page(asked, range, page).map_err(Err)?;
        after = whole_seconds(&mut read);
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
        if after.is_none() {
            return Ok(());
        }
    }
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
    Params(query): Params<StreamParams>,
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
    let (mut writer, events) = channel_of(&state.streams, ticket, resume);
    let last = Arc::clone(&events.last);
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
        *last.lock().unwrap_or_else(PoisonError::into_inner) = end_of(outcome);
    });
    Sse::new(events).into_response()
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/stream.rs"]
mod tests;
