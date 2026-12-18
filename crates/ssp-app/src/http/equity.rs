use crate::admin::rates::date_of;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::arrow::{Column, DAY_CURVE_COLUMNS, Format, POINT_COLUMNS, format_of, rows_reply};
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::filters::EquityQuery;
use crate::http::results::{Opened, checked, opened, table, unless_trial_lacks};
use crate::http::rows;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use ssp_core::adjust::curve::{moves_prices, view_curve};
use ssp_core::metrics::intraday::FillCost;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::view::ViewDay;
use time::Date;
use uuid::Uuid;

type Curve = (&'static str, Vec<Value>, &'static [Column]);

fn charged(fills: &[Fill]) -> Vec<FillCost> {
    fills
        .iter()
        .filter_map(|fill| {
            Some(FillCost {
                date: fill.date,
                ts: fill.ts,
                nano: fill.charges.total()?,
            })
        })
        .collect()
}

fn whole_days(opened: &Opened) -> Result<Curve, ApiError> {
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    Ok(("day", day_curve(&days), &DAY_CURVE_COLUMNS))
}

fn base_curve(opened: &Opened) -> Result<Curve, ApiError> {
    let Some(stored) = unless_trial_lacks::<EquityPoint>(opened, EQUITY_FILE)? else {
        return whole_days(opened);
    };
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    if moves_prices(&days) {
        return Ok(("day", day_curve(&days), &DAY_CURVE_COLUMNS));
    }
    let fills: Vec<Fill> = table(&opened.folder.join(FILLS_FILE))?;
    let points = view_curve(&stored, &days, &charged(&fills));
    let rows = points.iter().map(rows::view_point).collect();
    Ok(("downsampled", rows, &POINT_COLUMNS))
}

fn one_day(opened: &Opened, date: Date) -> Result<Curve, ApiError> {
    let stored: Vec<EquityPoint> =
        unless_trial_lacks(opened, EQUITY_FILE)?.ok_or_else(ApiError::not_found)?;
    let of_date = stored.iter().filter(|point| point.date == date);
    Ok((
        "downsampled",
        of_date.map(rows::point).collect(),
        &POINT_COLUMNS,
    ))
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
    let (resolution, points, columns) = match (date, opened.view) {
        (Some(date), _) => one_day(&opened, date)?,
        (None, None) => base_curve(&opened)?,
        (None, Some(_)) => whole_days(&opened)?,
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
