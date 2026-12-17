use super::iv::read_alone;
use super::{answered, day_refused, refused, session_of};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use crate::replay::alerts::{AlertAsked, Quotes, Rule, Watching};
use crate::replay::day::ReplayDay;
use crate::replay::{Handle, open_day};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use ssp_core::archive::chain::columns::{Column, PriceField};
use std::sync::Arc;
use uuid::Uuid;

const ALERT_REFUSED: &str = "alert_refused";
const PAISE_LEVEL: &str = "a whole number of paise from 1";
const DELTA_LEVEL: &str = "a number: the book's total delta, as the payoff gives it";
const CROSSES: &str = "above or below: the way the value crosses the level";
const OWN_SIDE: &str = "left out: a target or a stop-loss watches its own side";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertBody {
    pub kind: String,
    #[serde(default)]
    pub level_paise: Option<i64>,
    #[serde(default)]
    pub level: Option<f64>,
    #[serde(default)]
    pub crosses: Option<String>,
}

fn paise_of(body: &AlertBody) -> Result<i64, ApiError> {
    let paise = body.level_paise.filter(|paise| *paise >= 1);
    let paise = paise.ok_or_else(|| refused("level_paise", PAISE_LEVEL))?;
    match body.level {
        Some(_) => Err(refused("level", "left out: this alert takes level_paise")),
        None => Ok(paise),
    }
}

fn own_side(body: &AlertBody, rule: Rule) -> Result<Rule, ApiError> {
    match body.crosses {
        Some(_) => Err(refused("crosses", OWN_SIDE)),
        None => Ok(rule),
    }
}

fn crosses_of(body: &AlertBody) -> Result<Watching, ApiError> {
    match body.crosses.as_deref() {
        Some("above") => Ok(Watching::Rising),
        Some("below") => Ok(Watching::Falling),
        _ => Err(refused("crosses", CROSSES)),
    }
}

fn rule_of(body: &AlertBody) -> Result<Rule, ApiError> {
    match body.kind.as_str() {
        "target" => own_side(
            body,
            Rule::Target {
                paise: paise_of(body)?,
            },
        ),
        "stop_loss" => own_side(
            body,
            Rule::StopLoss {
                paise: paise_of(body)?,
            },
        ),
        "underlying" => Ok(Rule::Underlying {
            paise: paise_of(body)?,
            crosses: crosses_of(body)?,
        }),
        "delta" => {
            let level = body.level.filter(|level| level.is_finite());
            let level = level.ok_or_else(|| refused("level", DELTA_LEVEL))?;
            match body.level_paise {
                Some(_) => Err(refused(
                    "level_paise",
                    "left out: a delta alert takes level",
                )),
                None => Ok(Rule::Delta {
                    level,
                    crosses: crosses_of(body)?,
                }),
            }
        }
        _ => Err(refused("kind", "target, stop_loss, delta or underlying")),
    }
}

async fn quotes_for(state: &AppState, handle: &Handle, rule: &Rule) -> Result<Quotes, ApiError> {
    delta_quotes(state, handle, rule.needs_delta()).await
}

pub(super) async fn delta_quotes(
    state: &AppState,
    handle: &Handle,
    needed: bool,
) -> Result<Quotes, ApiError> {
    let wanted = needed && !handle.quotes_kept();
    let Some(ReplayDay::Chain(day)) = handle.day.upgrade().filter(|_| wanted) else {
        return Ok(None);
    };
    if day.axis_untrusted() {
        return Ok(None);
    }
    let sources = state.sources.clone();
    let sources = sources.ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let (cache, underlying, date) = (state.cache_dir.clone(), day.underlying(), day.date());
    let quotes = vec![
        Column::Price(PriceField::Bid),
        Column::Price(PriceField::Ask),
    ];
    let read = read_alone(move || open_day(&sources, cache, underlying, date, quotes)).await?;
    let read = read.map_err(|error| day_refused(&error))?;
    Ok(read.map(Arc::new))
}

async fn served(handle: &Handle, asked: AlertAsked, quotes: Quotes) -> Result<Value, ApiError> {
    let answer = handle.alerts(asked, quotes).await.map_err(answered)?;
    answer.map_err(|refusal| ApiError::book_refused(ALERT_REFUSED, refusal.code(), refusal.words()))
}

pub async fn list_alerts(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    Ok(Json(served(&handle, AlertAsked::List, None).await?))
}

pub async fn add_alert(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<AlertBody>,
) -> Result<Response, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let rule = rule_of(&body)?;
    let quotes = quotes_for(&state, &handle, &rule).await?;
    let added = served(&handle, AlertAsked::Add(rule), quotes).await?;
    Ok((StatusCode::CREATED, Json(added)).into_response())
}

pub async fn edit_alert(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, alert)): Ids<(Uuid, u16)>,
    Body(body): Body<AlertBody>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    let rule = rule_of(&body)?;
    let quotes = quotes_for(&state, &handle, &rule).await?;
    Ok(Json(
        served(&handle, AlertAsked::Edit(alert, rule), quotes).await?,
    ))
}

pub async fn remove_alert(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((id, alert)): Ids<(Uuid, u16)>,
) -> Result<StatusCode, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    served(&handle, AlertAsked::Remove(alert), None).await?;
    Ok(StatusCode::NO_CONTENT)
}
