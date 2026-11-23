use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller};
use crate::db::runs;
use crate::http::AppState;
use crate::http::arrow::{
    Column, DAY_COLUMNS, DAY_CURVE_COLUMNS, Format, POINT_COLUMNS, format_of, rows_reply,
};
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Ids, Params};
use crate::http::filters::{
    self, DailyQuery, DayAsked, EquityQuery, EventsQuery, FillsQuery, TradeAsked, TradesQuery,
    ViewQuery,
};
use crate::http::rows;
use crate::http::unknowns::{fills_of, marked, unknowns_of};
use crate::jobs::builder::run_folder;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::metrics::trades::trade_metrics;
use ssp_core::metrics::unknowns::parts::RowParts;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::table::{Table, read_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::{VIEW_DIR, ViewDay, ViewTrade};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(crate) struct Opened {
    pub(crate) folder: PathBuf,
    pub(crate) view: Option<Uuid>,
    trial: bool,
}

impl Opened {
    pub(crate) fn name(&self) -> Value {
        self.view.map_or(json!(BASE_VIEW), |id| json!(id))
    }

    fn view_tag(&self) -> (&'static str, String) {
        let name = self.view.map_or(BASE_VIEW.to_string(), |id| id.to_string());
        ("view", name)
    }

    pub(crate) fn view_file(&self, file: &str) -> PathBuf {
        let view = self.view.map_or(BASE_VIEW.to_string(), |id| id.to_string());
        self.folder
            .join(ANALYSIS_DIR)
            .join(view)
            .join(VIEW_DIR)
            .join(file)
    }
}

fn refused(problems: Vec<Detail>) -> ApiError {
    ApiError::validation("the query is refused", problems)
}

pub(crate) fn checked(problems: Vec<Detail>) -> Result<(), ApiError> {
    match problems.is_empty() {
        true => Ok(()),
        false => Err(refused(problems)),
    }
}

pub(crate) fn table<T: Table>(path: &Path) -> Result<Vec<T>, ApiError> {
    read_table(path).map_err(ApiError::internal)
}

fn untrialled<T: Table>(opened: &Opened, file: &str) -> Result<Vec<T>, ApiError> {
    match opened.trial {
        true => Err(ApiError::not_found()),
        false => table(&opened.folder.join(file)),
    }
}

pub(crate) async fn opened(
    state: &AppState,
    signed: &SignedIn,
    id: Uuid,
    asked: Option<&str>,
) -> Result<Opened, ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(signed);
    caller::run(pool, &caller, id, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    let run = runs::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if run.status != "done" {
        return Err(ApiError::conflict(format!(
            "the run has no results until it is done; it is {}",
            run.status
        )));
    }
    let data = state.app_data.as_ref().ok_or_else(|| {
        ApiError::unconfigured("SSP_APP_DATA_DIR is unset, so no results are kept")
    })?;
    let view = match asked {
        Some(BASE_VIEW) => None,
        Some(text) => {
            let problem = detail("adjustment", "base or an adjustment's id");
            let adjustment = Uuid::try_parse(text).map_err(|_| refused(vec![problem]))?;
            if !runs::has_adjustment(pool, id, adjustment).await? {
                return Err(ApiError::not_found());
            }
            Some(adjustment)
        }
        None => run.current_adjustment_id,
    };
    Ok(Opened {
        folder: run_folder(data, run.owner_id, id),
        view,
        trial: run.sweep_id.is_some(),
    })
}

pub(crate) async fn metrics_of(state: &AppState, opened: &Opened) -> Result<Value, ApiError> {
    match opened.view {
        None => read_json(&opened.folder.join(METRICS_FILE)).map_err(ApiError::internal),
        Some(adjustment) => runs::adjustment_metrics(state.pool()?, adjustment)
            .await?
            .ok_or_else(ApiError::not_found),
    }
}

pub async fn metrics(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<ViewQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let metrics = metrics_of(&state, &opened).await?;
    let unknown = unknowns_of(&state, &opened, &metrics).await?;
    Ok(Json(
        json!({ "view": opened.name(), "metrics": metrics, "unknown": unknown }),
    ))
}

pub async fn daily(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<DailyQuery>,
) -> Result<Response, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let format = format_of(query.format.as_deref(), &mut problems);
    let asked = DayAsked {
        dte: query.dte.as_deref(),
        weekday: query.weekday.as_deref(),
        month: query.month.as_deref(),
        date_from: query.date_from.as_deref(),
        date_to: query.date_to.as_deref(),
    };
    let filter = filters::day_filter(&asked, &mut problems);
    checked(problems)?;
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    let fills = fills_of(&opened)?;
    let parts = RowParts::new(&fills);
    let kept: Vec<Value> = days
        .iter()
        .filter(|viewed| {
            let day = &viewed.day;
            filter.holds(day.date, day.dte_nearest, day.weekday)
        })
        .map(|viewed| marked(rows::day(viewed), parts.day(&viewed.day)))
        .collect();
    match format {
        Format::Json => Ok(Json(json!({ "view": opened.name(), "days": kept })).into_response()),
        Format::Arrow => rows_reply(&DAY_COLUMNS, &kept, &[opened.view_tag()]),
    }
}

pub async fn trades(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<TradesQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let asked = TradeAsked {
        days: DayAsked {
            dte: query.dte.as_deref(),
            weekday: query.weekday.as_deref(),
            month: query.month.as_deref(),
            date_from: query.date_from.as_deref(),
            date_to: query.date_to.as_deref(),
        },
        side: query.side.as_deref(),
        leg: query.leg.as_deref(),
        exit_reason: query.exit_reason.as_deref(),
        result: query.result.as_deref(),
    };
    let filter = filters::trade_filter(&asked, &mut problems);
    let (by, descending) =
        filters::sort_of(query.sort.as_deref(), query.order.as_deref(), &mut problems);
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let viewed: Vec<ViewTrade> = table(&opened.view_file(TRADES_FILE))?;
    let mut kept: Vec<ViewTrade> = viewed
        .into_iter()
        .filter(|trade| filter.holds(trade))
        .collect();
    let metrics = trade_metrics(&kept);
    let fills = fills_of(&opened)?;
    let parts = RowParts::new(&fills);
    let unpriced = kept
        .iter()
        .filter(|viewed| viewed.trade.net_pnl.is_none())
        .count();
    let unknown = json!({ "parts": parts.trades(&kept), "trades": unpriced });
    filters::sorted(&mut kept, by, descending);
    let total = kept.len();
    let (items, next_cursor) = paged.take(kept);
    let items: Vec<Value> = items
        .iter()
        .map(|viewed| marked(rows::trade(viewed), parts.trade(&viewed.trade)))
        .collect();
    Ok(Json(json!({
        "view": opened.name(),
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
        "metrics": {
            "trades": metrics.trades,
            "win_rate": metrics.win_rate,
            "avg_win": metrics.avg_win,
            "avg_loss": metrics.avg_loss,
        },
        "unknown": unknown,
    })))
}

pub async fn fills(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<FillsQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let trade_id = query.trade_id.as_deref().and_then(|text| {
        let parsed = text.parse::<u32>().ok();
        if parsed.is_none() {
            problems.push(detail("trade_id", "a trade's number"));
        }
        parsed
    });
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let fills: Vec<Fill> = table(&opened.folder.join(FILLS_FILE))?;
    let chosen: Vec<Fill> = match trade_id {
        None => fills,
        Some(trade_id) => {
            let trades: Vec<Trade> = table(&opened.folder.join(TRADES_FILE))?;
            let trade = trades
                .iter()
                .find(|trade| trade.trade_id == trade_id)
                .ok_or_else(ApiError::not_found)?;
            let ends = [Some(trade.entry_fill_id), trade.exit_fill_id];
            fills
                .into_iter()
                .filter(|fill| ends.contains(&Some(fill.fill_id)))
                .collect()
        }
    };
    let total = chosen.len();
    let (items, next_cursor) = paged.take(chosen);
    let items: Vec<Value> = items.iter().map(rows::fill).collect();
    Ok(Json(json!({
        "view": opened.name(),
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
    })))
}

fn day_curve(days: &[ViewDay]) -> Vec<Value> {
    let mut equity = Some(0i64);
    days.iter()
        .filter(|viewed| viewed.kept)
        .map(|viewed| {
            equity = equity
                .zip(viewed.day.net_pnl)
                .and_then(|(sum, net)| sum.checked_add(net));
            json!({ "date": viewed.day.date.to_string(), "equity_paise": equity })
        })
        .collect()
}

pub async fn equity(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<EquityQuery>,
) -> Result<Response, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let format = format_of(query.format.as_deref(), &mut problems);
    let date = query
        .date
        .as_deref()
        .and_then(|text| date_of("date", text, &mut problems));
    checked(problems)?;
    let (resolution, points, columns): (_, Vec<Value>, &[Column]) = match (date, opened.view) {
        (None, Some(_)) => {
            let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
            ("day", day_curve(&days), &DAY_CURVE_COLUMNS)
        }
        _ => {
            let stored: Vec<EquityPoint> = untrialled(&opened, EQUITY_FILE)?;
            let points = stored
                .iter()
                .filter(|point| date.is_none_or(|date| point.date == date))
                .map(rows::point)
                .collect();
            ("downsampled", points, &POINT_COLUMNS)
        }
    };
    match format {
        Format::Json => Ok(Json(json!({
            "view": opened.name(),
            "resolution": resolution,
            "points": points,
        }))
        .into_response()),
        Format::Arrow => {
            let tags = [opened.view_tag(), ("resolution", resolution.to_string())];
            rows_reply(columns, &points, &tags)
        }
    }
}

pub async fn events(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<EventsQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, Some(BASE_VIEW)).await?;
    let mut problems = Vec::new();
    let date = query
        .date
        .as_deref()
        .and_then(|text| date_of("date", text, &mut problems));
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let stored: Vec<Event> = untrialled(&opened, EVENTS_FILE)?;
    let kind = query.kind.as_deref();
    let kept: Vec<Event> = stored
        .into_iter()
        .filter(|event| date.is_none_or(|date| event.date == date))
        .filter(|event| kind.is_none_or(|kind| event.kind == kind))
        .collect();
    let total = kept.len();
    let (items, next_cursor) = paged.take(kept);
    let items: Vec<Value> = items.iter().map(rows::event).collect();
    Ok(Json(json!({
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
    })))
}
