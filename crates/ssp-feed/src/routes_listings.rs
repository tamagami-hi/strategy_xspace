use crate::db::holdings;
use crate::envelope::{Keys, Meta, Params, RequestId, answer};
use crate::http::{FeedState, blocking, date_of};
use crate::refresh::catalogue;
use crate::routes::{respond, untrusted_allowed};
use crate::routes_indices::file_address;
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::candles::equity::Held;
use ssp_core::catalogue::build::Query as CatalogueQuery;
use ssp_core::feed::Feed;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::parse_address;
use ssp_core::feed::candle_keys::Asked;
use ssp_core::feed::instruments::{InstrumentQuery, InstrumentRow, Listed, kind_named, missing};
use ssp_core::instrument::{InstrumentKey, Kind, OptionSide};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const LIST_LIMIT: usize = 1_000;
const CANDLE_TIMEFRAMES: [&str; 8] = ["1m", "3m", "5m", "10m", "15m", "30m", "60m", "1d"];

#[derive(Debug, Deserialize)]
pub struct UnderlyingsParams {
    from: Option<String>,
    to: Option<String>,
    allow_untrusted: Option<String>,
}

pub async fn underlyings(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Params(query): Params<UnderlyingsParams>,
) -> Response {
    let answered = async {
        let asked = CatalogueQuery {
            from: query.from.as_deref().map(date_of).transpose()?,
            to: query.to.as_deref().map(date_of).transpose()?,
            include_untrusted_days: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        if asked.from.zip(asked.to).is_some_and(|(from, to)| from > to) {
            return Err(FeedError::BadTime("from is after to".to_string()));
        }
        state.feed()?;
        let (listing, tables) = (state.listing()?, state.tables());
        let data = blocking(move || catalogue(&listing, &tables, &asked)).await?;
        Ok(answer(data, &Meta::new("archive", &id)))
    };
    respond(&id, answered.await)
}

#[derive(Debug, Deserialize)]
pub struct InstrumentsParams {
    q: Option<String>,
    kind: Option<String>,
    underlying: Option<String>,
    expiry: Option<String>,
    date: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

impl InstrumentsParams {
    fn named(&self) -> Vec<&'static str> {
        let given = [
            ("q", self.q.is_some()),
            ("kind", self.kind.is_some()),
            ("underlying", self.underlying.is_some()),
            ("expiry", self.expiry.is_some()),
            ("date", self.date.is_some()),
            ("limit", self.limit.is_some()),
            ("cursor", self.cursor.is_some()),
        ];
        let named = given.into_iter().filter(|(_, present)| *present);
        named.map(|(name, _)| name).collect()
    }
}

#[derive(Debug, Clone)]
struct Shown {
    row: InstrumentRow,
    seconds: bool,
    candles: bool,
}

fn instrument_json(shown: &Shown) -> Value {
    let row = &shown.row;
    let key = &row.key;
    let timeframes: &[&str] = if shown.candles {
        &CANDLE_TIMEFRAMES
    } else {
        &[]
    };
    let mut object = json!({
        "key": key.to_string(),
        "kind": key.kind().prefix(),
        "exchange": key.exchange().name(),
        "underlying": key.name(),
        "has_seconds": shown.seconds,
        "candle_timeframes": timeframes,
    });
    if matches!(key.kind(), Kind::Eq | Kind::Sfut) {
        object["tradingsymbol"] = json!(key.name());
    }
    if let Some(expiry) = key.expiry() {
        object["expiry"] = json!(expiry.to_string());
    }
    if key.side() != OptionSide::None {
        object["strike_paise"] = json!(key.strike_paise());
        object["option_type"] = json!(key.side().name());
    }
    if let Some(first) = row.first_date {
        object["first_date"] = json!(first.to_string());
    }
    if let Some(last) = row.last_date {
        object["last_date"] = json!(last.to_string());
    }
    if let Some(token) = row.broker_token {
        object["broker_token"] = json!(token.to_string());
    }
    object
}

fn database(error: sqlx::Error) -> FeedError {
    FeedError::Internal(error.to_string())
}

fn query_of(query: &InstrumentsParams) -> Result<InstrumentQuery, FeedError> {
    let date = query.date.as_deref().map(date_of).transpose()?;
    let expiry = query.expiry.as_deref().map(date_of).transpose()?;
    let needed = missing(query.underlying.as_deref(), date, expiry);
    if !needed.is_empty() {
        return Err(FeedError::BadRequest(format!(
            "a listing needs {}",
            needed.join(" and ")
        )));
    }
    Ok(InstrumentQuery {
        underlying: query.underlying.clone().unwrap_or_default(),
        date,
        expiry,
        kind: query.kind.as_deref().map(kind_named).transpose()?,
        q: query.q.clone(),
        limit: query.limit.unwrap_or(LIST_LIMIT).min(LIST_LIMIT),
        after: query.cursor.as_deref().map(parse_address).transpose()?,
    })
}

async fn listing(
    state: &FeedState,
    query: &InstrumentsParams,
    id: &RequestId,
) -> Result<Response, FeedError> {
    let asked = query_of(query)?;
    let (feed, listing, tables) = (state.feed()?, state.listing()?, state.tables());
    let matrix_date =
        asked.matrix_date(|name, expiry| tables.scanned.matrix.latest_future(name, expiry));
    let held = match (state.pool.as_ref(), matrix_date) {
        (Some(pool), Some(date)) => holdings::held_on(pool, date, &asked.underlying)
            .await
            .map_err(database)?,
        _ => Vec::new(),
    };
    let (shared, scanned) = (Arc::clone(&listing), Arc::clone(&tables.scanned));
    let wide = InstrumentQuery {
        limit: usize::MAX / 2,
        ..asked.clone()
    };
    let mut page = blocking(move || {
        let listed = Listed {
            days: &shared.days,
            scans: &scanned.index,
        };
        feed.instruments(&wide, listed, &held)
    })
    .await?;
    let keys: Vec<InstrumentKey> = page.rows.iter().map(|row| row.key).collect();
    let spans = match state.pool.as_ref() {
        Some(pool) => holdings::spans(pool, &keys).await.map_err(database)?,
        None => Default::default(),
    };
    let listed = Listed {
        days: &listing.days,
        scans: &tables.scanned.index,
    };
    listed.dated(&mut page.rows, &spans);
    let candles = candle_keys(state, &asked).await?;
    let mut joined: BTreeMap<InstrumentKey, Shown> = page
        .rows
        .into_iter()
        .map(|row| {
            let candles = candles.contains(&row.key);
            (
                row.key,
                Shown {
                    row,
                    seconds: true,
                    candles,
                },
            )
        })
        .collect();
    for key in candles.iter().filter(|key| asked.fits(key)) {
        joined.entry(*key).or_insert(Shown {
            row: bare(*key),
            seconds: false,
            candles: true,
        });
    }
    let mut shown: Vec<Shown> = joined
        .into_values()
        .take(asked.limit.saturating_add(1))
        .collect();
    let more = shown.len() > asked.limit;
    shown.truncate(asked.limit);
    let mut meta = Meta::new("archive", id);
    meta.next_cursor = shown
        .last()
        .filter(|_| more)
        .map(|last| last.row.key.to_string());
    meta.truncated_at = meta.next_cursor.is_some().then_some("limit");
    let rows = shown.iter().map(instrument_json).collect();
    Ok(answer(Value::Array(rows), &meta))
}

fn bare(key: InstrumentKey) -> InstrumentRow {
    InstrumentRow {
        key,
        first_date: None,
        last_date: None,
        broker_token: None,
    }
}

async fn candle_keys(
    state: &FeedState,
    asked: &InstrumentQuery,
) -> Result<BTreeSet<InstrumentKey>, FeedError> {
    let Some(files) = state.candles.clone() else {
        return Ok(BTreeSet::new());
    };
    let wanted = match (asked.date, asked.expiry) {
        (Some(date), _) => Asked::Day(date),
        (None, Some(expiry)) => Asked::Expiry(expiry),
        (None, None) => return Ok(BTreeSet::new()),
    };
    if let Some(index) = state.lists.index_named(&asked.underlying) {
        let Asked::Day(date) = wanted else {
            return Ok(BTreeSet::new());
        };
        return blocking(move || {
            let held = files
                .index_dates(index.exchange, &index.name)
                .contains(&date);
            Ok(index.key.into_iter().filter(|_| held).collect())
        })
        .await;
    }
    let lists = Arc::clone(&state.lists);
    let name = asked.underlying.clone();
    blocking(move || {
        let stocks = lists.stocks.read();
        let listed = |date| stocks.held(date, &name) == Held::Listed;
        files.listed_keys(&name, wanted, &listed)
    })
    .await
}

async fn holds_candles(state: &FeedState, key: InstrumentKey) -> Result<bool, FeedError> {
    let Some(files) = state.candles.clone() else {
        return Ok(false);
    };
    if state.lists.listed_index(&key) {
        return Ok(true);
    }
    let known = state.lists.stocks.read().knows(key.name());
    blocking(move || files.holds_key(&key, known)).await
}

async fn found(
    state: &FeedState,
    feed: Arc<Feed>,
    key: InstrumentKey,
) -> Result<Option<InstrumentRow>, FeedError> {
    let (listing, tables) = (state.listing()?, state.tables());
    let (held, spans) = match state.pool.as_ref() {
        Some(pool) => (
            holdings::holding(pool, &key, None)
                .await
                .map_err(database)?,
            holdings::spans(pool, &[key]).await.map_err(database)?,
        ),
        None => (None, Default::default()),
    };
    let (shared, scanned) = (Arc::clone(&listing), Arc::clone(&tables.scanned));
    let chained = blocking(move || {
        feed.holds(
            &key,
            Listed {
                days: &shared.days,
                scans: &scanned.index,
            },
        )
    })
    .await?;
    if held.is_none() && !chained {
        return Ok(None);
    }
    let mut rows = [InstrumentRow {
        key,
        first_date: None,
        last_date: None,
        broker_token: held.and_then(|(_, holding)| holding.kite_token),
    }];
    Listed {
        days: &listing.days,
        scans: &tables.scanned.index,
    }
    .dated(&mut rows, &spans);
    let [row] = rows;
    Ok(Some(row))
}

async fn lookup(
    state: &FeedState,
    given: &[String],
    query: &InstrumentsParams,
    id: &RequestId,
) -> Result<Response, FeedError> {
    let beside = query.named();
    if !beside.is_empty() {
        return Err(FeedError::BadRequest(format!(
            "key is asked alone: drop {}",
            beside.join(", ")
        )));
    }
    let [text] = given else {
        return Err(FeedError::BadRequest(
            "one key is asked at a time".to_string(),
        ));
    };
    let key = file_address(state, text)?;
    let candles = holds_candles(state, key).await?;
    let archived = match (state.feed(), state.listing()) {
        (Ok(feed), Ok(_)) => found(state, feed, key).await?,
        (Err(error), _) | (_, Err(error)) if !candles => return Err(error),
        _ => None,
    };
    let shown = match archived {
        Some(row) => Shown {
            row,
            seconds: true,
            candles,
        },
        None if candles => Shown {
            row: bare(key),
            seconds: false,
            candles,
        },
        None => {
            return Err(FeedError::UnknownSecurity(format!(
                "no scanned day or candle file holds {key}"
            )));
        }
    };
    Ok(answer(instrument_json(&shown), &Meta::new("archive", id)))
}

pub async fn instruments(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Keys(given): Keys,
    Params(query): Params<InstrumentsParams>,
) -> Response {
    let answered = if given.is_empty() {
        listing(&state, &query, &id).await
    } else {
        lookup(&state, &given, &query, &id).await
    };
    respond(&id, answered)
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes_listings.rs"]
mod tests;
