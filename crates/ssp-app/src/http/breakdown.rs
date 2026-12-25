use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::cancelled::Cancelled;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Ids, Params};
use crate::http::filters::{self, TradeFilter, TradesQuery};
use crate::http::results::{Opened, checked, opened, table};
use crate::http::run_days::{Sessions, basis};
use crate::http::run_files::RunFiles;
use crate::http::unknowns::{fills_of, marked};
use crate::http::whole_trades::{WholeTrade, listed, parts_of};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::costs::units::pnl_paise;
use ssp_core::metrics::counted::TradeUnit;
use ssp_core::metrics::trades::{TradeMetrics, net_metrics};
use ssp_core::metrics::unknowns::parts::RowParts;
use ssp_core::metrics::value::Metric;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::ViewTrade;
use std::collections::BTreeMap;
use time::OffsetDateTime;
use uuid::Uuid;

const UNKNOWN: &str = "unknown";
const VIX_BAND_X100: i64 = 500;
const X100: i64 = 100;
const NANOS_PER_MILLI: i128 = 1_000_000;
const THEN: &str = "+";

#[derive(Debug, Deserialize)]
pub struct BreakdownQuery {
    pub by: String,
    pub count: Option<String>,
    #[serde(flatten)]
    pub filters: TradesQuery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Dte,
    Weekday,
    Month,
    Hour,
    ExitReason,
    Leg,
    VixBand,
}

struct Broken {
    rows: Vec<Value>,
    unit: TradeUnit,
    sessions: Option<Sessions>,
}

impl By {
    fn named(text: &str) -> Option<Self> {
        match text {
            "dte" => Some(Self::Dte),
            "weekday" => Some(Self::Weekday),
            "month" => Some(Self::Month),
            "hour" => Some(Self::Hour),
            "exit_reason" => Some(Self::ExitReason),
            "leg" => Some(Self::Leg),
            "vix_band" => Some(Self::VixBand),
            _ => None,
        }
    }
}

fn hour_of(entry_ts: i64) -> Option<u8> {
    let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(entry_ts) * NANOS_PER_MILLI);
    Some(at.ok()?.to_offset(IST).hour())
}

fn band_of(vix_x100: i64) -> (i64, String) {
    let lower = vix_x100.div_euclid(VIX_BAND_X100) * VIX_BAND_X100;
    let upper = lower + VIX_BAND_X100;
    (lower, format!("{}-{}", lower / X100, upper / X100))
}

fn unknown_key() -> (i64, String) {
    (i64::MAX, UNKNOWN.to_string())
}

fn key_of(by: By, viewed: &ViewTrade) -> (i64, String) {
    let trade = &viewed.trade;
    let numbered =
        |number: Option<i64>| number.map_or_else(unknown_key, |value| (value, value.to_string()));
    match by {
        By::Dte => numbered(trade.dte.map(i64::from)),
        By::Weekday => (
            i64::from(trade.weekday as u8),
            trade.weekday.name().to_string(),
        ),
        By::Month => (0, trade.entry_date.to_string()[..7].to_string()),
        By::Hour => numbered(hour_of(trade.entry_ts).map(i64::from)),
        By::ExitReason => (0, trade.exit_reason.name().to_string()),
        By::Leg => numbered(Some(i64::from(trade.leg))),
        By::VixBand => trade.vix_entry.map_or_else(unknown_key, band_of),
    }
}

fn paise_of(nano: i128) -> i64 {
    pnl_paise(nano) as i64
}

fn value_of(metric: &Metric) -> Value {
    serde_json::to_value(metric).map_or(Value::Null, |metric| metric["value"].clone())
}

fn row_of(key: &str, nets: Vec<Option<i128>>, legs: usize) -> Value {
    let trades = nets.len();
    let TradeMetrics {
        win_rate,
        avg_win,
        avg_loss,
        ..
    } = net_metrics(nets.clone());
    let nets: Vec<i128> = nets.into_iter().collect::<Option<_>>().unwrap_or_default();
    let known = !nets.is_empty();
    json!({
        "key": key,
        "trades": trades,
        "legs": legs,
        "win_rate": value_of(&win_rate),
        "net_pnl_paise": known.then(|| paise_of(nets.iter().sum())),
        "avg_win_paise": value_of(&avg_win),
        "avg_loss_paise": value_of(&avg_loss),
        "max_profit_paise": nets.iter().max().map(|net| paise_of(*net)),
        "max_loss_paise": nets.iter().min().map(|net| paise_of(*net)),
    })
}

fn unit_of(text: Option<&str>, by: Option<By>, problems: &mut Vec<Detail>) -> TradeUnit {
    match text {
        None | Some("legs") => TradeUnit::Legs,
        Some("positions") if by == Some(By::Leg) => {
            problems.push(detail(
                "by",
                "a position holds every leg: count legs to group by leg",
            ));
            TradeUnit::Positions
        }
        Some("positions") => TradeUnit::Positions,
        Some(_) => {
            problems.push(detail("count", "legs or positions"));
            TradeUnit::Legs
        }
    }
}

fn by_legs(opened: &Opened, by: By, filter: &TradeFilter) -> Result<Broken, ApiError> {
    let mut viewed: Vec<ViewTrade> = table(&opened.view_file(TRADES_FILE))?;
    let sessions = Sessions::read(opened)?;
    if let Some(sessions) = &sessions {
        sessions.on_trades(&mut viewed);
    }
    let fills = fills_of(opened)?;
    Cancelled::read(opened)?.on_trades(&mut viewed, &fills);
    let mut groups: BTreeMap<(i64, String), Vec<ViewTrade>> = BTreeMap::new();
    for trade in viewed.into_iter().filter(|trade| filter.holds(trade)) {
        groups.entry(key_of(by, &trade)).or_default().push(trade);
    }
    let parts = RowParts::new(&fills);
    let rows = groups
        .iter()
        .map(|((_, key), trades)| {
            let nets = trades.iter().map(|viewed| viewed.trade.net_pnl).collect();
            marked(row_of(key, nets, trades.len()), parts.trades(trades))
        })
        .collect();
    Ok(Broken {
        rows,
        unit: TradeUnit::Legs,
        sessions,
    })
}

fn whole_key_of(by: By, trade: &WholeTrade) -> (i64, String) {
    match by {
        By::ExitReason => match trade.exit_reasons() {
            reasons if reasons.is_empty() => unknown_key(),
            reasons => (0, reasons.join(THEN)),
        },
        _ => key_of(by, trade.first()),
    }
}

fn by_positions(opened: &Opened, by: By, filter: &TradeFilter) -> Result<Broken, ApiError> {
    let files = RunFiles::new(opened);
    let listed = listed(&files, filter)?;
    let mut groups: BTreeMap<(i64, String), Vec<WholeTrade>> = BTreeMap::new();
    for trade in listed.trades {
        groups
            .entry(whole_key_of(by, &trade))
            .or_default()
            .push(trade);
    }
    let parts = RowParts::new(files.fills()?);
    let rows = groups
        .iter()
        .map(|((_, key), trades)| {
            let nets = trades.iter().map(WholeTrade::net).collect();
            let legs = trades.iter().map(|trade| trade.legs.len()).sum();
            marked(row_of(key, nets, legs), parts_of(trades, &parts))
        })
        .collect();
    Ok(Broken {
        rows,
        unit: listed.unit,
        sessions: listed.sessions,
    })
}

pub async fn breakdown(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<BreakdownQuery>,
) -> Result<Json<Value>, ApiError> {
    let asked = &query.filters;
    let opened = opened(&state, &signed, id, asked.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let by = By::named(&query.by);
    if by.is_none() {
        let named = "dte, weekday, month, hour, exit_reason, leg or vix_band";
        problems.push(detail("by", named));
    }
    let unit = unit_of(query.count.as_deref(), by, &mut problems);
    let filter = filters::trade_filter(&asked.asked(), &mut problems);
    checked(problems)?;
    let by = by.ok_or_else(|| ApiError::internal("by was checked"))?;
    let broken = match unit {
        TradeUnit::Legs => by_legs(&opened, by, &filter)?,
        TradeUnit::Positions => by_positions(&opened, by, &filter)?,
    };
    Ok(Json(json!({
        "view": opened.name(),
        "by": query.by,
        "trades_counted": broken.unit,
        "dte_basis": basis(broken.sessions.as_ref()),
        "rows": broken.rows,
    })))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/breakdown.rs"]
mod tests;
