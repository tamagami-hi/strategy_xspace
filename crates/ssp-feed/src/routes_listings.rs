use crate::envelope::{Meta, Params, RequestId, Segment, answer};
use crate::http::{FeedState, blocking, date_of};
use crate::refresh::catalogue;
use crate::routes::{respond, untrusted_allowed};
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::catalogue::build::Query as CatalogueQuery;
use ssp_core::feed::FeedError;
use ssp_core::feed::instruments::{InstrumentQuery, InstrumentRow, KindFilter};
use ssp_core::registry::key::Key;

const LIST_LIMIT: usize = 1_000;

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
        let (feed, listing, tables) = (state.feed()?, state.listing()?, state.tables());
        let data = blocking(move || catalogue(&feed, &listing, &tables, &asked)).await?;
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

fn instrument_json(row: &InstrumentRow) -> Value {
    let key = &row.instrument.key;
    let mut object = json!({
        "key": key.spelling(),
        "kind": key.kind().prefix(),
        "exchange": key.exchange_code(),
        "underlying": key.symbol(),
        "has_seconds": row.has_seconds,
        "candle_timeframes": [],
    });
    if let Some(id) = row.instrument.security_id {
        object["security_id"] = json!(id);
    }
    if matches!(key, Key::Stock { .. } | Key::StockFuture { .. }) {
        object["tradingsymbol"] = json!(key.symbol());
    }
    if let Some(expiry) = key.expiry() {
        object["expiry"] = json!(expiry.to_string());
    }
    if let Some(side) = key.side() {
        object["strike_paise"] = json!(key.strike_paise());
        object["option_type"] = json!(match side {
            ssp_core::archive::chain::columns::Side::Call => "CE",
            ssp_core::archive::chain::columns::Side::Put => "PE",
        });
    }
    if let Some(first) = row.first_date {
        object["first_date"] = json!(first.to_string());
    }
    if let Some(last) = row.last_date {
        object["last_date"] = json!(last.to_string());
    }
    object
}

pub async fn instruments(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Params(query): Params<InstrumentsParams>,
) -> Response {
    let answered = async {
        let after = query
            .cursor
            .as_deref()
            .map(|text| {
                text.parse()
                    .map_err(|_| FeedError::BadRequest(format!("{text} is not a cursor")))
            })
            .transpose()?;
        let asked = InstrumentQuery {
            q: query.q.clone(),
            kind: query.kind.as_deref().map(KindFilter::parse).transpose()?,
            underlying: query.underlying.clone(),
            expiry: query.expiry.as_deref().map(date_of).transpose()?,
            date: query.date.as_deref().map(date_of).transpose()?,
            limit: query.limit.unwrap_or(LIST_LIMIT).min(LIST_LIMIT),
            after,
        };
        let found = state.feed()?.instruments(&asked);
        let mut meta = Meta::new("archive", &id);
        meta.next_cursor = found.next_after.map(|after| after.to_string());
        meta.truncated_at = meta.next_cursor.is_some().then_some("limit");
        let rows = found.rows.iter().map(instrument_json).collect();
        Ok(answer(Value::Array(rows), &meta))
    };
    respond(&id, answered.await)
}

pub async fn instrument(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Segment(address): Segment,
) -> Response {
    let answered = async {
        let (row, token) = state.feed()?.instrument(&address)?;
        let mut object = instrument_json(&row);
        if let Some(token) = token {
            object["broker_token"] = json!(token);
        }
        Ok(answer(object, &Meta::new("archive", &id)))
    };
    respond(&id, answered.await)
}
