use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::holdings;
use crate::http::AppState;
use crate::http::chain_expiries::ChainExpiries;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::minutes::{MinuteDays, minute_days};
use crate::http::replays::scanned::scan_read;
use crate::jobs::transcode::LIMIT_BYTES;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::feed::address::Origin;
use ssp_core::feed::instruments::{
    DAY_NEEDED, InstrumentQuery, InstrumentRow, UNDERLYING_NEEDED, kind_named, missing,
};
use ssp_core::feed::{Feed, FeedError};
use ssp_core::instrument::{InstrumentKey, OptionSide};
use ssp_core::store::day_source::StoreAccess;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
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
    pub key: Option<String>,
    pub q: Option<String>,
    pub date: Option<String>,
    pub expiry: Option<String>,
    pub kind: Option<String>,
    pub underlying: Option<String>,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
}

impl InstrumentsQuery {
    fn beside_key(&self) -> Vec<&'static str> {
        let given = [
            ("q", self.q.is_some()),
            ("date", self.date.is_some()),
            ("expiry", self.expiry.is_some()),
            ("kind", self.kind.is_some()),
            ("underlying", self.underlying.is_some()),
            ("limit", self.limit.is_some()),
            ("cursor", self.cursor.is_some()),
        ];
        let named = given.into_iter().filter(|(_, present)| *present);
        named.map(|(name, _)| name).collect()
    }
}

pub(crate) fn key_named(field: &str, text: &str) -> Result<InstrumentKey, ApiError> {
    let parsed = InstrumentKey::parse(text).and_then(|key| key.check_kind().map(|()| key));
    parsed.map_err(|error| ApiError::key_refused(field, text, &error))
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
    })
    .and_then(|feed| scan_read(state).map(|_| feed))
}

fn origin_of(source: &str) -> Result<Origin, FeedError> {
    let named = source.strip_prefix(INDEX_SOURCE);
    match named {
        Some(index) => Origin::parse(&format!("{CHAIN_ORIGIN}{index}")),
        None => Origin::parse(source),
    }
}

fn minutes_of(
    origin: Origin,
    candles: Option<&Path>,
    seconds: &BTreeSet<Date>,
    kept: &ChainExpiries,
) -> Option<MinuteDays> {
    match (origin, candles) {
        (Origin::Chain(underlying), Some(root)) => {
            let name = underlying.name();
            Some(minute_days(root, name).with_expiries((root, name), seconds, kept))
        }
        (Origin::Chain(_), None) => Some(MinuteDays::default()),
        _ => None,
    }
}

fn expiries_view(minutes: &MinuteDays) -> Value {
    let named = minutes.expiries.iter();
    let named = named.map(|(date, expiry)| (date.to_string(), json!(expiry.to_string())));
    Value::Object(named.collect())
}

pub async fn days(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<DaysQuery>,
) -> Result<Json<Value>, ApiError> {
    let feed = feed_of(&state)?;
    let origin = origin_of(&asked.source).map_err(ApiError::from_feed)?;
    let candles = state.candles_dir.clone();
    let kept = Arc::clone(&state.chain_expiries);
    let read = move || {
        let rows = feed.days(origin, Date::MIN, Date::MAX)?;
        let seconds: BTreeSet<Date> = rows.iter().map(|day| day.date).collect();
        let minutes = minutes_of(origin, candles.as_deref(), &seconds, &kept);
        Ok::<_, FeedError>((rows, seconds, minutes))
    };
    let (rows, held, minutes) = tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let chain = matches!(origin, Origin::Chain(_));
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
    let minute_expiries = minutes.as_ref().map(expiries_view);
    let unreadable = minutes.map(|minutes| minutes.unreadable);
    Ok(Json(json!({
        "days": days,
        "minute_days": minute_days,
        "minute_expiries": minute_expiries,
        "minutes_unreadable": unreadable,
    })))
}

fn instrument_view(row: &InstrumentRow) -> Value {
    let key = &row.key;
    let option = key.side() != OptionSide::None;
    json!({
        "key": key.to_string(),
        "kind": key.kind().prefix(),
        "underlying": key.name(),
        "expiry": key.expiry().map(|expiry| expiry.to_string()),
        "strike_paise": option.then(|| key.strike_paise()),
        "option_type": option.then(|| key.side().name()),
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
    let expiry = asked
        .expiry
        .as_deref()
        .and_then(|text| date_of("expiry", text, &mut problems));
    let asked_day = asked.date.is_some() || asked.expiry.is_some();
    for needed in missing(asked.underlying.as_deref(), date, expiry) {
        match needed {
            UNDERLYING_NEEDED => problems.push(detail(UNDERLYING_NEEDED, "required")),
            DAY_NEEDED if !asked_day => {
                problems.push(detail(DAY_NEEDED, "a date or an expiry is required"));
            }
            _ => {}
        }
    }
    if !problems.is_empty() {
        return Err(ApiError::validation("the request is refused", problems));
    }
    let after = asked
        .cursor
        .as_deref()
        .map(|text| key_named("cursor", text));
    let kind = asked.kind.as_deref().map(kind_named).transpose();
    Ok(InstrumentQuery {
        underlying: asked.underlying.clone().unwrap_or_default(),
        date,
        expiry,
        kind: kind.map_err(ApiError::from_feed)?,
        q: asked.q.clone(),
        limit: asked.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MOST_LIMIT),
        after: after.transpose()?,
    })
}

async fn listing(state: &AppState, asked: &InstrumentsQuery) -> Result<Value, ApiError> {
    let feed = feed_of(state)?;
    let query = instrument_query(asked)?;
    let listing = state
        .catalogues
        .listing()
        .ok_or_else(ApiError::scan_unread)?;
    let matrix = listing.matrix();
    let matrix_date = query.matrix_date(|name, expiry| matrix.latest_future(name, expiry));
    let pool = state.pool()?;
    let held = match matrix_date {
        Some(date) => holdings::held_on(pool, date, &query.underlying).await?,
        None => Vec::new(),
    };
    let read = move || {
        let mut page = feed.instruments(&query, listing.listed(), &held)?;
        let keys: Vec<InstrumentKey> = page.rows.iter().map(|row| row.key).collect();
        Ok::<_, FeedError>((
            std::mem::take(&mut page.rows),
            page.next_after,
            keys,
            listing,
        ))
    };
    let (mut rows, next_after, keys, listing) = tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let spans = holdings::spans(pool, &keys).await?;
    listing.listed().dated(&mut rows, &spans);
    let items: Vec<Value> = rows.iter().map(instrument_view).collect();
    let next_cursor = next_after.map(|after| after.to_string());
    Ok(json!({ "items": items, "next_cursor": next_cursor, "total": null }))
}

async fn lookup(state: &AppState, asked: &InstrumentsQuery, text: &str) -> Result<Value, ApiError> {
    let beside = asked.beside_key();
    if !beside.is_empty() {
        let problems = beside
            .iter()
            .map(|name| detail(name, "not asked beside key"))
            .collect();
        return Err(ApiError::validation("key is asked alone", problems));
    }
    let feed = feed_of(state)?;
    let key = key_named("key", text)?;
    let listing = state
        .catalogues
        .listing()
        .ok_or_else(ApiError::scan_unread)?;
    let pool = state.pool()?;
    let held = holdings::holding(pool, &key, None).await?;
    let spans = holdings::spans(pool, &[key]).await?;
    let read = move || {
        let chained = feed.holds(&key, listing.listed())?;
        Ok::<_, FeedError>((chained, listing))
    };
    let (chained, listing) = tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    if held.is_none() && !chained {
        return Err(ApiError::not_found());
    }
    let token = held.and_then(|(_, holding)| holding.kite_token);
    let mut rows = [InstrumentRow {
        key,
        first_date: None,
        last_date: None,
        broker_token: token,
    }];
    listing.listed().dated(&mut rows, &spans);
    let mut answer = instrument_view(&rows[0]);
    answer["attributes"] = json!({ "kite_token": token.map(|token| token.to_string()) });
    Ok(answer)
}

pub async fn instruments(
    State(state): State<AppState>,
    _: SignedIn,
    Params(asked): Params<InstrumentsQuery>,
) -> Result<Json<Value>, ApiError> {
    let answer = match asked.key.as_deref() {
        Some(text) => lookup(&state, &asked, text).await?,
        None => listing(&state, &asked).await?,
    };
    Ok(Json(answer))
}
