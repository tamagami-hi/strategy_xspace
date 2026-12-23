use crate::envelope::{Meta, RequestId, answer};
use crate::http::{CandleLists, FeedState};
use crate::routes::respond;
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde_json::{Value, json};
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::feed::FeedError;
use ssp_core::feed::candle_indices::IndexRow;
use ssp_core::instrument::{InstrumentKey, KeyError, Kind, Symbol};
use std::sync::{Arc, PoisonError};

impl CandleLists {
    pub fn indices(&self) -> Option<Arc<Vec<IndexRow>>> {
        self.indices
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn listed_index(&self, key: &InstrumentKey) -> bool {
        key.kind() == Kind::Idx
            && self
                .indices()
                .is_some_and(|rows| rows.iter().any(|row| row.key == Some(*key)))
    }

    pub fn unclassified_index(&self, name: &str) -> Option<IndexRow> {
        if exchange_of(UnderlyingKind::Index, name).is_some() {
            return None;
        }
        let rows = self.indices()?;
        rows.iter()
            .find(|row| row.key.is_some() && row.name == name)
            .cloned()
    }

    pub fn is_index_alone(&self, name: &str) -> bool {
        self.unclassified_index(name).is_some() && !self.stocks.read().knows(name)
    }
}

pub fn list_indices(state: &FeedState) {
    let Some(files) = &state.candles else {
        return;
    };
    let rows = files.indices();
    *state
        .lists
        .indices
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(rows));
}

pub(crate) fn file_address(state: &FeedState, text: &str) -> Result<InstrumentKey, FeedError> {
    let key = InstrumentKey::parse(text)?;
    match key.check_kind() {
        Ok(()) if state.lists.is_index_alone(key.name()) => {
            Err(FeedError::from(KeyError::KindMismatch {
                name: Symbol::new(key.name())?,
                kind: key.kind(),
                index: true,
            }))
        }
        Ok(()) => Ok(key),
        Err(_) if state.lists.listed_index(&key) => Ok(key),
        Err(error) => Err(error.into()),
    }
}

fn index_json(row: &IndexRow) -> Value {
    let mut object = json!({
        "name": row.name,
        "exchange": row.exchange.name(),
        "first_date": row.first_date.to_string(),
        "last_date": row.last_date.to_string(),
    });
    if let Some(key) = row.key {
        object["key"] = json!(key.to_string());
    }
    object
}

pub async fn indices(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
) -> Response {
    let answered = state
        .lists
        .indices()
        .filter(|_| state.candles.is_some())
        .ok_or_else(|| FeedError::Unconfigured("the indices are not listed yet".to_string()))
        .map(|rows| {
            let rows: Vec<Value> = rows.iter().map(index_json).collect();
            answer(Value::Array(rows), &Meta::new("candles", &id))
        });
    respond(&id, answered)
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes_indices.rs"]
mod tests;
