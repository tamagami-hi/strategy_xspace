use crate::envelope::{Meta, Params, RequestId, answer};
use crate::http::{FeedState, blocking, date_of};
use crate::minute_sources::minute_catalogue;
use crate::routes::{respond, untrusted_allowed};
use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use serde::Deserialize;
use ssp_core::catalogue::build::Query as CatalogueQuery;
use ssp_core::feed::FeedError;
use std::sync::{Arc, PoisonError};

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
        let root = state.candles.clone();
        let lists = Arc::clone(&state.lists);
        let data = blocking(move || {
            let minutes = lists
                .minutes
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let root = root.as_ref().map(|files| files.root.as_path());
            minute_catalogue(
                (&listing, &tables),
                (root, minutes.as_deref(), &lists.stocks),
                &asked,
            )
        })
        .await?;
        Ok(answer(data, &Meta::new("archive", &id)))
    };
    respond(&id, answered.await)
}
