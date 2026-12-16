use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::minutes::{MinuteDays, minute_days};
use crate::http::replays::scanned::scan_read;
use crate::jobs::transcode::LIMIT_BYTES;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::feed::address::Origin;
use ssp_core::feed::instruments::{InstrumentQuery, InstrumentRow, KindFilter};
use ssp_core::feed::{Feed, FeedError};
use ssp_core::store::day_source::StoreAccess;
use std::collections::BTreeSet;
use time::Date;

const DEFAULT_LIMIT: usize = 50;
const MOST_LIMIT: usize = 500;
const INDEX_SOURCE: &str = "index:";
const CHAIN_ORIGIN: &str = "chain:";
const SCHEMA_ONE: u8 = 1;
const SCHEMA_TWO: u8 = 2;

#[derive(Debug, Deserialize)]
pub struct DaysQuery {
    pub source: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct InstrumentsQuery {
    pub q: Option<String>,
    pub date: Option<String>,
    pub kind: Option<String>,
    pub underlying: Option<String>,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
}

pub(crate) fn feed_of(state: &AppState) -> Result<Feed, ApiError> {
    let sources = state
        .sources
        .as_ref()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let store = state.cache_dir.clone().map(|cache| StoreAccess {
        cache,
        limit: LIMIT_BYTES,
        allow_untrusted: false,
    });
    Ok(Feed {
        archive: sources.archive.clone(),
        store,
        registry: {
            scan_read(state)?;
            let registry = state.catalogues.registry();
            registry.ok_or_else(ApiError::scan_unread)?
        },
    })
}

fn origin_of(source: &str) -> Result<Origin, FeedError> {
    let named = source.strip_prefix(INDEX_SOURCE);
    match named {
        Some(index) => Origin::parse(&format!("{CHAIN_ORIGIN}{index}")),
        None => Origin::parse(source),
    }
}

pub async fn days(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<DaysQuery>,
) -> Result<Json<Value>, ApiError> {
    let feed = feed_of(&state)?;
    let origin = origin_of(&asked.source).map_err(ApiError::from_feed)?;
    let candles = state.candles_dir.clone();
    let read = move || {
        let rows = feed.days(origin, Date::MIN, Date::MAX)?;
        let minutes = match (origin, candles) {
            (Origin::Chain(underlying), Some(root)) => Some(minute_days(&root, underlying.name())),
            (Origin::Chain(_), None) => Some(MinuteDays::default()),
            _ => None,
        };
        Ok::<_, FeedError>((rows, minutes))
    };
    let (rows, minutes) = tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let chain = matches!(origin, Origin::Chain(_));
    let held: BTreeSet<Date> = rows.iter().map(|day| day.date).collect();
    let days: Vec<Value> = rows
        .iter()
        .map(|day| {
            let schema = if day.axis_untrusted {
                SCHEMA_ONE
            } else {
                SCHEMA_TWO
            };
            json!({
                "date": day.date.to_string(),
                "in_store": day.in_store,
                "seconds": day.seconds,
                "expiry": day.expiry.map(|expiry| expiry.to_string()),
                "schema_version": chain.then_some(schema),
                "axis_trusted": !day.axis_untrusted,
                "minutes": minutes.as_ref().map(|minutes| minutes.chain.contains(&day.date)),
            })
        })
        .collect();
    let minute_days = minutes.as_ref().map(|minutes| {
        minutes
            .held
            .difference(&held)
            .map(Date::to_string)
            .collect::<Vec<String>>()
    });
    let unreadable = minutes.map(|minutes| minutes.unreadable);
    Ok(Json(json!({
        "days": days,
        "minute_days": minute_days,
        "minutes_unreadable": unreadable,
    })))
}

fn instrument_view(row: &InstrumentRow) -> Value {
    let key = &row.instrument.key;
    let option_type = key.side().map(|side| match side {
        Side::Call => "CE",
        Side::Put => "PE",
    });
    json!({
        "security_id": row.instrument.security_id,
        "key": key.spelling(),
        "kind": key.kind().prefix(),
        "underlying": key.symbol(),
        "expiry": key.expiry().map(|expiry| expiry.to_string()),
        "strike_paise": key.side().map(|_| key.strike_paise()),
        "option_type": option_type,
        "first_date": row.first_date.map(|date| date.to_string()),
        "last_date": row.last_date.map(|date| date.to_string()),
    })
}

fn instrument_query(asked: &InstrumentsQuery) -> Result<InstrumentQuery, ApiError> {
    let mut problems = Vec::new();
    let date = asked
        .date
        .as_deref()
        .and_then(|text| date_of("date", text, &mut problems));
    let after = asked.cursor.as_deref().map(str::parse);
    if matches!(after, Some(Err(_))) {
        problems.push(detail("cursor", "not a cursor"));
    }
    if !problems.is_empty() {
        return Err(ApiError::validation("the request is refused", problems));
    }
    let kind = asked.kind.as_deref().map(KindFilter::parse).transpose();
    Ok(InstrumentQuery {
        q: asked.q.clone(),
        kind: kind.map_err(ApiError::from_feed)?,
        underlying: asked.underlying.clone(),
        expiry: None,
        date,
        limit: asked.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MOST_LIMIT),
        after: after.and_then(Result::ok),
    })
}

pub async fn instruments(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<InstrumentsQuery>,
) -> Result<Json<Value>, ApiError> {
    let query = instrument_query(&asked)?;
    let page = feed_of(&state)?.instruments(&query);
    let items: Vec<Value> = page.rows.iter().map(instrument_view).collect();
    let next_cursor = page.next_after.map(|after| after.to_string());
    Ok(Json(
        json!({ "items": items, "next_cursor": next_cursor, "total": null }),
    ))
}

pub async fn instrument(
    State(state): State<AppState>,
    _: SignedIn,
    Ids(id): Ids<u32>,
) -> Result<Json<Value>, ApiError> {
    let feed = feed_of(&state)?;
    let found = feed.instrument(&id.to_string());
    let (row, token) = found.map_err(ApiError::from_feed)?;
    let mut answer = instrument_view(&row);
    answer["attributes"] = json!({ "kite_token": token });
    Ok(Json(answer))
}
