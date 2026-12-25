use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::arrow::{Column, DAY_CURVE_COLUMNS, Format, POINT_COLUMNS, format_of, rows_reply};
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Ids, Params};
use crate::http::filters::EquityQuery;
use crate::http::results::{Opened, checked, opened, table, unless_trial_lacks};
use crate::http::rows;
use crate::http::run_files::RunFiles;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use ssp_core::adjust::counted::CountedOn;
use ssp_core::adjust::curve::{ViewPoint, moves_prices, view_curve};
use ssp_core::adjust::thin::{FEWEST_POINTS, MOST_POINTS, Step, Thinning, thinned};
use ssp_core::metrics::intraday::FillCost;
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::fills::Fill;
use ssp_core::results::view::ViewDay;
use time::Date;
use uuid::Uuid;

const EVERY_POINT: &str = "all";

struct Curve {
    resolution: &'static str,
    points: Vec<Value>,
    columns: &'static [Column],
    thinning: Option<Thinning>,
}

impl Curve {
    fn of_days(points: Vec<Value>) -> Self {
        Self {
            resolution: "day",
            points,
            columns: &DAY_CURVE_COLUMNS,
            thinning: None,
        }
    }

    fn whole(points: Vec<Value>) -> Self {
        Self {
            resolution: "downsampled",
            points,
            columns: &POINT_COLUMNS,
            thinning: None,
        }
    }

    fn of_points(points: Vec<ViewPoint>, most: usize) -> Self {
        let (kept, thinning) = thinned(points, most);
        Self {
            thinning,
            ..Self::whole(kept.iter().map(rows::view_point).collect())
        }
    }
}

fn most_of(asked: Option<&str>, problems: &mut Vec<Detail>) -> usize {
    match asked {
        None => MOST_POINTS,
        Some(EVERY_POINT) => usize::MAX,
        Some(text) => {
            let most = text.parse().ok().filter(|most| *most >= FEWEST_POINTS);
            most.unwrap_or_else(|| {
                let problem = format!("{FEWEST_POINTS} or more, or {EVERY_POINT}");
                problems.push(detail("most_points", &problem));
                MOST_POINTS
            })
        }
    }
}

fn thinning_view(Thinning { points_total, step }: Thinning) -> Value {
    match step {
        Step::PartOfDay { steps_per_day } => {
            json!({ "points_total": points_total, "steps_per_day": steps_per_day })
        }
        Step::Days { days_per_step } => {
            json!({ "points_total": points_total, "days_per_step": days_per_step })
        }
    }
}

fn charged(fills: &[Fill], counted_on: &CountedOn) -> Vec<FillCost> {
    fills
        .iter()
        .filter_map(|fill| {
            Some(FillCost {
                date: counted_on.date_of(fill.date),
                ts: fill.ts,
                nano: fill.charges.total()?,
            })
        })
        .collect()
}

fn whole_days(opened: &Opened) -> Result<Curve, ApiError> {
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    Ok(Curve::of_days(day_curve(&days)))
}

fn base_curve(opened: &Opened, most: usize) -> Result<Curve, ApiError> {
    let Some(stored) = unless_trial_lacks::<EquityPoint>(opened, EQUITY_FILE)? else {
        return whole_days(opened);
    };
    let days: Vec<ViewDay> = table(&opened.view_file(DAILY_FILE))?;
    if moves_prices(&days) {
        return Ok(Curve::of_days(day_curve(&days)));
    }
    let files = RunFiles::new(opened);
    let costs = charged(files.fills()?, &files.counted_on()?);
    let points = view_curve(&stored, &days, &costs);
    Ok(Curve::of_points(points, most))
}

fn one_day(opened: &Opened, date: Date) -> Result<Curve, ApiError> {
    let stored: Vec<EquityPoint> =
        unless_trial_lacks(opened, EQUITY_FILE)?.ok_or_else(ApiError::not_found)?;
    let of_date = stored.iter().filter(|point| point.date == date);
    Ok(Curve::whole(of_date.map(rows::point).collect()))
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
    let most = most_of(query.most_points.as_deref(), &mut problems);
    if query.date.is_some() && query.most_points.is_some() {
        problems.push(detail("most_points", "one date's points are never thinned"));
    }
    checked(problems)?;
    let curve = match (date, opened.view) {
        (Some(date), _) => one_day(&opened, date)?,
        (None, None) => base_curve(&opened, most)?,
        (None, Some(_)) => whole_days(&opened)?,
    };
    let thinning = curve.thinning.map(thinning_view);
    match format {
        Format::Json => {
            let mut answer = json!({
                "view": opened.name(),
                "resolution": curve.resolution,
                "points": curve.points,
            });
            if let Some(thinning) = thinning {
                answer["thinned"] = thinning;
            }
            Ok(Json(answer).into_response())
        }
        Format::Arrow => {
            let mut tags = vec![
                opened.view_tag(),
                ("resolution", curve.resolution.to_string()),
            ];
            tags.extend(thinning.map(|thinning| ("thinned", thinning.to_string())));
            rows_reply(curve.columns, &curve.points, &tags)
        }
    }
}
