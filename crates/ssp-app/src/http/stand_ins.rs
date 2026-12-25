use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::catalogue::Catalogues;
use crate::db::caller::{self, Caller};
use crate::db::strategies;
use crate::http::AppState;
use crate::http::candle_days::CATALOGUE_UNBUILT;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::run_ohlc::candle_catalogue;
use crate::http::run_setup::saved_document;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::backtest::matrix::name;
use ssp_core::backtest::stood_in::stand_ins_of;
use ssp_core::catalogue::build::Query;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::{BarTimeframe, DataMode};
use ssp_core::stand_ins::StandIns;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct StandInsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub data_mode: Option<String>,
    pub bar_timeframe: Option<String>,
    pub include_untrusted_days: Option<bool>,
}

struct Asked {
    range: (Date, Date),
    mode: DataMode,
    bar: Option<BarTimeframe>,
    include_untrusted_days: bool,
}

fn checked(asked: &StandInsQuery) -> Result<Asked, ApiError> {
    let mut problems = Vec::new();
    let from = date_of(
        "from",
        asked.from.as_deref().unwrap_or_default(),
        &mut problems,
    );
    let to = date_of("to", asked.to.as_deref().unwrap_or_default(), &mut problems);
    let range = from.zip(to);
    if range.is_some_and(|(from, to)| from > to) {
        problems.push(detail("from", "after to"));
    }
    let mode = asked.data_mode.as_deref().and_then(DataMode::from_name);
    if mode.is_none() {
        problems.push(detail("data_mode", "per_second, ohlc or hybrid"));
    }
    let named = asked.bar_timeframe.as_deref();
    let bar = named.and_then(BarTimeframe::from_name);
    if named.is_some() && bar.is_none() {
        problems.push(detail(
            "bar_timeframe",
            "1m, 3m, 5m, 10m, 15m, 30m, 60m or 1d",
        ));
    }
    match (range, mode) {
        (Some(range), Some(mode)) if problems.is_empty() => Ok(Asked {
            range,
            mode,
            bar,
            include_untrusted_days: asked.include_untrusted_days.unwrap_or(false),
        }),
        _ => Err(ApiError::validation("the request is refused", problems)),
    }
}

fn older_days(catalogues: &Catalogues, document: &Document, asked: &Asked) -> Option<Query> {
    let (from, to) = asked.range;
    let own = catalogues.own_rows_from(document)?;
    let last = own.previous_day()?.min(to);
    (from <= last).then_some(Query {
        from: Some(from),
        to: Some(last),
        include_untrusted_days: asked.include_untrusted_days,
    })
}

async fn named(state: &AppState, document: &Document, asked: &Asked) -> Result<StandIns, ApiError> {
    let mut found = StandIns::default();
    let Some(query) = older_days(&state.catalogues, document, asked) else {
        return Ok(found);
    };
    if asked.mode != DataMode::Ohlc {
        let seconds = state.catalogues.answer(&query);
        let seconds = seconds.ok_or_else(|| ApiError::unconfigured(CATALOGUE_UNBUILT))?;
        found.join(stand_ins_of(document, &seconds));
    }
    if asked.mode != DataMode::PerSecond {
        let minutes = candle_catalogue(state, document, asked.bar, query).await?;
        found.join(stand_ins_of(document, &minutes));
    }
    Ok(found)
}

pub async fn stand_ins(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, version)): Ids<(Uuid, i32)>,
    Params(asked): Params<StandInsQuery>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    if !caller::owns_strategy(pool, &Caller::of(&signed), id).await? {
        return Err(ApiError::not_found());
    }
    let asked = checked(&asked)?;
    let saved = strategies::version(pool, id, version).await?;
    let document = saved_document(&saved.ok_or_else(ApiError::not_found)?.spec.0)?;
    let found = named(&state, &document, &asked).await?;
    Ok(Json(json!({ "notes": found.sentences(name(&document)) })))
}
