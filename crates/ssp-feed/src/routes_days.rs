use crate::envelope::{Failure, Meta, Params, RequestId, answer};
use crate::http::{CandleLists, FeedState, blocking, date_of};
use crate::stock_lists::stock_exchange;
use axum::Extension;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::candles::calendar::{
    Calendar, CandleDate, chain_dates, chain_expiries, index_days, stock_days,
};
use ssp_core::candles::equity::equity_place;
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::feed::FeedError;
use ssp_core::feed::address::Origin;
use ssp_core::feed::days::DayRow;
use ssp_core::feed::stock_spot::StockSpot;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::Date;

const CANDLES: &str = "candles";
const MOST_DAYS: i64 = 366;

#[derive(Debug, Deserialize)]
pub(crate) struct DaysQuery {
    source: String,
    underlying: Option<String>,
    from: String,
    to: String,
}

struct CandleDays {
    rows: Vec<Value>,
    unread: u64,
    unreadable: Vec<String>,
}

fn day_source(text: &str) -> Result<Origin, FeedError> {
    let bad = || FeedError::BadRequest(format!("{text} is not a source"));
    match text {
        "stocks" => Ok(Origin::Matrix(MatrixKind::Stocks)),
        "index_fno" => Ok(Origin::Matrix(MatrixKind::IndexFno)),
        _ => text
            .strip_prefix("index:")
            .and_then(Underlying::from_name)
            .map(Origin::Chain)
            .ok_or_else(bad),
    }
}

fn day_json(row: &DayRow) -> Value {
    let mut day = json!({
        "date": row.date.to_string(),
        "in_store": row.in_store,
        "axis_untrusted": row.axis_untrusted,
    });
    if let Some(seconds) = row.seconds {
        day["seconds"] = json!(seconds);
    }
    if let Some(expiry) = row.expiry {
        day["expiry"] = json!(expiry.to_string());
    }
    day
}

pub(crate) async fn days(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Params(query): Params<DaysQuery>,
) -> Response {
    let answered = async {
        if query.source == CANDLES {
            return candle_answer(&state, &id, &query).await;
        }
        if query.underlying.is_some() {
            return Err(FeedError::BadRequest(
                "underlying is asked with source=candles alone".to_string(),
            ));
        }
        let feed = state.feed()?;
        let origin = day_source(&query.source)?;
        let (from, to) = (date_of(&query.from)?, date_of(&query.to)?);
        let rows = blocking(move || feed.days(origin, from, to)).await?;
        let mut meta = Meta::new("archive", &id);
        meta.origin = Some(origin.name());
        Ok::<_, FeedError>(answer(
            Value::Array(rows.iter().map(day_json).collect()),
            &meta,
        ))
    };
    match answered.await {
        Ok(response) => response,
        Err(error) => Failure::of(&error, &id).into_response(),
    }
}

async fn candle_answer(
    state: &FeedState,
    id: &RequestId,
    query: &DaysQuery,
) -> Result<Response, FeedError> {
    let name = query
        .underlying
        .clone()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            FeedError::BadRequest("source=candles asks for an underlying".to_string())
        })?;
    let files = state
        .candles
        .clone()
        .ok_or_else(|| FeedError::Unconfigured("no candle data".to_string()))?;
    let (from, to) = (date_of(&query.from)?, date_of(&query.to)?);
    if (to - from).whole_days() + 1 > MOST_DAYS {
        return Err(FeedError::SpanTooLarge(format!(
            "{from} to {to} is over {MOST_DAYS} days"
        )));
    }
    let lists = Arc::clone(&state.lists);
    let read = match lists.unclassified_index(&name) {
        Some(index) => {
            blocking(move || {
                let rows = files
                    .index_dates(index.exchange, &index.name)
                    .into_iter()
                    .filter(|date| (from..=to).contains(date))
                    .map(|date| json!({"date": date.to_string(), "spot": true}))
                    .collect();
                Ok(CandleDays {
                    rows,
                    unread: 0,
                    unreadable: Vec::new(),
                })
            })
            .await?
        }
        None => blocking(move || candle_days(&files.root, &lists, &name, (from, to))).await?,
    };
    let mut meta = Meta::new(CANDLES, id);
    meta.unread_days = Some(read.unread);
    meta.unreadable = Some(read.unreadable);
    Ok(answer(Value::Array(read.rows), &meta))
}

fn candle_days(
    root: &Path,
    lists: &CandleLists,
    name: &str,
    (from, to): (Date, Date),
) -> Result<CandleDays, FeedError> {
    let unknown = || FeedError::UnknownSecurity(format!("{name} has no candle days"));
    let index = exchange_of(UnderlyingKind::Index, name).is_some();
    let (kind, calendar) = match index {
        true => (UnderlyingKind::Index, index_days(root, name)),
        false => (UnderlyingKind::Stock, stock_days(root, name)),
    };
    let calendar = calendar.map_err(|error| FeedError::UnknownSecurity(error.to_string()))?;
    let known = match index {
        true => !calendar.days.is_empty(),
        false => stock_is_known(lists, name, &calendar),
    };
    if !known {
        return Err(unknown());
    }
    let within: Vec<CandleDate> = calendar
        .days
        .iter()
        .filter(|day| (from..=to).contains(&day.date))
        .copied()
        .collect();
    let expiries = chain_expiries(root, kind, name, &chain_dates(&within));
    let mut read = CandleDays {
        rows: Vec::new(),
        unread: 0,
        unreadable: folders(&calendar),
    };
    for day in &within {
        let row = match index {
            true => Some(json!({
                "date": day.date.to_string(),
                "spot": day.spot,
                "chain": day.chain,
                "vix": day.vix,
                "futures": day.futures,
            })),
            false => stock_row(lists, name, day, &mut read),
        };
        if let Some(row) = row {
            read.rows.push(with_expiry(row, &expiries, day.date));
        }
    }
    Ok(read)
}

fn stock_row(
    lists: &CandleLists,
    name: &str,
    day: &CandleDate,
    read: &mut CandleDays,
) -> Option<Value> {
    let spot = StockSpot::of(&lists.stocks.read(), day.spot, name, day.date);
    match spot {
        StockSpot::NoCash if !day.chain && !day.futures => return None,
        StockSpot::Unread => read.unread += 1,
        StockSpot::Refused => {
            if let Some(exchange) = stock_exchange() {
                let file = equity_place(exchange, day.date).relative();
                read.unreadable.push(file.display().to_string());
            }
        }
        StockSpot::Held | StockSpot::NoCash => {}
    }
    Some(json!({
        "date": day.date.to_string(),
        "spot": spot.shown(),
        "spot_unknown": spot.unknown(),
        "chain": day.chain,
        "futures": day.futures,
    }))
}

fn stock_is_known(lists: &CandleLists, name: &str, calendar: &Calendar) -> bool {
    let read = lists.stocks.read();
    read.knows(name)
        || calendar
            .days
            .iter()
            .any(|day| day.chain || day.futures || (day.spot && !read.is_read(day.date)))
}

fn folders(calendar: &Calendar) -> Vec<String> {
    calendar
        .unreadable
        .iter()
        .map(|folder| folder.display().to_string())
        .collect()
}

fn with_expiry(mut row: Value, expiries: &BTreeMap<Date, Date>, date: Date) -> Value {
    if let Some(expiry) = expiries.get(&date) {
        row["expiry"] = json!(expiry.to_string());
    }
    row
}
