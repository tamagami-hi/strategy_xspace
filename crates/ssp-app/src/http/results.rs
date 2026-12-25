use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller};
use crate::db::runs;
use crate::http::AppState;
use crate::http::arrow::{DAY_COLUMNS, Format, format_of, rows_reply};
use crate::http::cancelled::Cancelled;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Ids, Params};
use crate::http::fill_candles::{candles_of, with_candles};
use crate::http::filters::{
    self, DailyQuery, DayAsked, EventsQuery, FillsQuery, TradesQuery, ViewQuery,
};
use crate::http::left_out::{gone_fills, left_out_rows};
use crate::http::positions::{by_position, positions_of, shown_figures, with_position};
use crate::http::rows;
use crate::http::run_days::{Sessions, basis};
use crate::http::run_files::RunFiles;
use crate::http::unknowns::{left_out_of, marked, unknowns_of, with_left_out};
use crate::jobs::builder::run_folder;
use crate::jobs::days_not_run;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use ssp_core::adjust::last_trades::last_trades;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::metrics::unknowns::parts::RowParts;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::orders::BrokerageOrders;
use ssp_core::results::table::{Table, read_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::{VIEW_DIR, ViewDay, ViewTrade};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(crate) struct Opened {
    pub(crate) folder: PathBuf,
    pub(crate) view: Option<Uuid>,
    pub(crate) trial: bool,
}

impl Opened {
    pub(crate) fn name(&self) -> Value {
        self.view.map_or(json!(BASE_VIEW), |id| json!(id))
    }

    pub(crate) fn view_tag(&self) -> (&'static str, String) {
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

pub(crate) fn unless_trial_lacks<T: Table>(
    opened: &Opened,
    file: &str,
) -> Result<Option<Vec<T>>, ApiError> {
    let path = opened.folder.join(file);
    match opened.trial && !path.is_file() {
        true => Ok(None),
        false => table(&path).map(Some),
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

pub(crate) async fn metrics_of(state: &AppState, files: &RunFiles<'_>) -> Result<Value, ApiError> {
    let opened = files.opened;
    let stored = match opened.view {
        None => read_json(&opened.folder.join(METRICS_FILE)).map_err(ApiError::internal)?,
        Some(adjustment) => runs::adjustment_metrics(state.pool()?, adjustment)
            .await?
            .ok_or_else(ApiError::not_found)?,
    };
    Ok(by_position(files, stored))
}

pub async fn metrics(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<ViewQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let files = RunFiles::new(&opened);
    let metrics = metrics_of(&state, &files).await?;
    let unknown = unknowns_of(&state, &files, &metrics).await?;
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
    let files = RunFiles::new(&opened);
    let mut days: Vec<ViewDay> = files.view_days()?.to_vec();
    let record = files.record()?;
    let sessions = Sessions::of(record);
    if let Some(sessions) = &sessions {
        sessions.on_days(&mut days);
    }
    let counted_on = files.counted_on()?;
    let parts = RowParts::counted(files.fills()?, &counted_on);
    let priced = last_trades(files.fills()?, &days, |date| counted_on.date_of(date));
    let left_out = left_out_of(record);
    let kept: Vec<Value> = days
        .iter()
        .filter(|viewed| {
            let day = &viewed.day;
            filter.holds(day.date, day.dte_nearest, day.weekday)
        })
        .map(|viewed| {
            let row = marked(rows::day(viewed), parts.day(&viewed.day));
            let mut row = with_left_out(row, left_out.get(&viewed.day.date));
            let own = priced.as_ref();
            if let Some(day) = own.and_then(|priced| priced.days.get(&viewed.day.date)) {
                row["last_trades"] = json!(day.exits);
            }
            row
        })
        .collect();
    let basis = basis(sessions.as_ref());
    match format {
        Format::Json => {
            let mut answer = json!({
                "view": opened.name(),
                "dte_basis": basis,
                "crosses_after_gaps": record.and_then(|record| record.crosses_after_gaps.as_ref()),
                "held_decisions": record.and_then(|record| record.held_decisions.as_ref()),
                "left_out_cycles": record.and_then(|record| record.left_out_cycles.as_ref()),
                "days": kept,
            });
            let left = days_not_run::read(&opened.folder);
            if !left.is_empty() {
                answer["not_run"] = json!(left);
            }
            Ok(Json(answer).into_response())
        }
        Format::Arrow => rows_reply(
            &DAY_COLUMNS,
            &kept,
            &[opened.view_tag(), ("dte_basis", basis.to_string())],
        ),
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
    let filter = filters::trade_filter(&query.asked(), &mut problems);
    let (by, descending) =
        filters::sort_of(query.sort.as_deref(), query.order.as_deref(), &mut problems);
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let files = RunFiles::new(&opened);
    let mut viewed: Vec<ViewTrade> = files.view_trades()?.to_vec();
    let sessions = Sessions::of(files.record()?);
    if let Some(sessions) = &sessions {
        sessions.on_trades(&mut viewed);
    }
    let fills = files.fills()?;
    Cancelled::of(files.events()?.unwrap_or_default()).on_trades(&mut viewed, fills);
    let positions = positions_of(files.books(), &viewed);
    let mut kept: Vec<ViewTrade> = viewed
        .into_iter()
        .filter(|trade| filter.holds(trade))
        .collect();
    let metrics = shown_figures(&kept, positions.as_ref());
    let parts = RowParts::new(fills);
    let candles = candles_of(&opened)?;
    let unpriced = kept
        .iter()
        .filter(|viewed| viewed.trade.net_pnl.is_none())
        .count();
    let unknown = json!({ "parts": parts.trades(&kept), "trades": unpriced });
    filters::sorted(&mut kept, by, descending);
    let total = kept.len();
    let (items, next_cursor) = paged.take(kept);
    let position = |viewed: &ViewTrade| {
        let numbers = positions.as_ref()?;
        numbers.get(&viewed.trade.trade_id).copied()
    };
    let items: Vec<Value> = items
        .iter()
        .map(|viewed| {
            let row = marked(rows::trade(viewed), parts.trade(&viewed.trade));
            let row = with_candles(row, &viewed.trade, candles.as_ref());
            with_position(row, position(viewed))
        })
        .collect();
    Ok(Json(json!({
        "view": opened.name(),
        "dte_basis": basis(sessions.as_ref()),
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
        "metrics": metrics,
        "unknown": unknown,
        "left_out": left_out_rows(&files)?,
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
    let mut fills: Vec<Fill> = table(&opened.folder.join(FILLS_FILE))?;
    Cancelled::read(&opened)?.on_fills(&mut fills);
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
    let orders = BrokerageOrders::read(&opened.folder).map_err(ApiError::internal)?;
    let fills = orders.as_ref().map(|orders| &orders.fills);
    let slicing = |fill: &Fill| fills.and_then(|fills| fills.get(&fill.fill_id));
    let files = RunFiles::new(&opened);
    let gone = gone_fills(&files)?;
    let counted_on = files.counted_on()?;
    let items: Vec<Value> = items
        .iter()
        .map(|fill| {
            let row = rows::sliced(rows::fill(fill), slicing(fill));
            let row = rows::counted_on(row, fill.date, counted_on.date_of(fill.date));
            rows::left_out(row, gone.contains(&fill.fill_id))
        })
        .collect();
    Ok(Json(json!({
        "view": opened.name(),
        "items": items,
        "next_cursor": next_cursor,
        "total": total,
    })))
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
    let stored: Vec<Event> =
        unless_trial_lacks(&opened, EVENTS_FILE)?.ok_or_else(ApiError::not_found)?;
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
