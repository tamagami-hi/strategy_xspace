use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::cancelled::Cancelled;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::fill_candles::{ByFill, candles_of, with_candles};
use crate::http::filters::{self, SortBy, TradeFilter, TradeResult, TradesQuery};
use crate::http::left_out::left_out_rows;
use crate::http::positions::{positions_of, with_position};
use crate::http::results::{checked, opened};
use crate::http::rows;
use crate::http::run_days::{Sessions, basis};
use crate::http::run_files::RunFiles;
use crate::http::unknowns::marked;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use ssp_core::metrics::counted::TradeUnit;
use ssp_core::metrics::trades::net_metrics;
use ssp_core::metrics::unknowns::parts::RowParts;
use ssp_core::results::fills::FillReason;
use ssp_core::results::view::ViewTrade;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use uuid::Uuid;

const MS_PER_SECOND: i64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WholeTrade {
    pub(crate) position: Option<u32>,
    pub(crate) legs: Vec<ViewTrade>,
}

fn sum<T: Copy>(
    mut parts: impl Iterator<Item = Option<T>>,
    zero: T,
    add: fn(T, T) -> Option<T>,
) -> Option<T> {
    parts.try_fold(zero, |total, part| add(total, part?))
}

fn closed_for(leg: &ViewTrade, reason: FillReason) -> bool {
    leg.trade.exit_ts.is_some() && leg.trade.exit_reason == reason
}

impl WholeTrade {
    pub(crate) fn first(&self) -> &ViewTrade {
        &self.legs[0]
    }

    pub(crate) fn net(&self) -> Option<i128> {
        let nets = self.legs.iter().map(|leg| leg.trade.net_pnl);
        sum(nets, 0, i128::checked_add)
    }

    pub(crate) fn exit_ts(&self) -> Option<i64> {
        let exits: Option<Vec<i64>> = self.legs.iter().map(|leg| leg.trade.exit_ts).collect();
        exits?.into_iter().max()
    }

    pub(crate) fn exit_reasons(&self) -> Vec<&'static str> {
        let closed_at = |leg: &ViewTrade| {
            let second = leg.trade.exit_ts?.div_euclid(MS_PER_SECOND);
            Some((second, leg.trade.exit_reason.name()))
        };
        let mut closed: Vec<(i64, &'static str)> = self.legs.iter().filter_map(closed_at).collect();
        closed.sort_unstable();
        let mut reasons: Vec<&'static str> = Vec::new();
        for (_, reason) in closed {
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        reasons
    }

    fn kept_by(&self, filter: &TradeFilter) -> bool {
        let first = &self.first().trade;
        let any = |holds: &dyn Fn(&ViewTrade) -> bool| self.legs.iter().any(holds);
        let result = filter.result.is_none_or(|result| {
            self.net().is_some_and(|net| match result {
                TradeResult::Win => net > 0,
                TradeResult::Loss => net < 0,
            })
        });
        let days = &filter.days;
        days.holds(first.entry_date, first.dte, first.weekday)
            && result
            && filter
                .side
                .is_none_or(|side| any(&|leg| leg.trade.side == side))
            && filter.leg.is_none_or(|at| any(&|leg| leg.trade.leg == at))
            && filter
                .exit_reason
                .is_none_or(|reason| any(&|leg| closed_for(leg, reason)))
    }
}

pub(crate) fn whole_trades(
    viewed: Vec<ViewTrade>,
    positions: Option<&BTreeMap<u32, u32>>,
) -> Vec<WholeTrade> {
    let mut grouped: BTreeMap<(Option<u32>, u32), WholeTrade> = BTreeMap::new();
    for leg in viewed {
        let id = leg.trade.trade_id;
        let position = positions.and_then(|numbers| numbers.get(&id).copied());
        let alone = position.map_or(id, |_| 0);
        let trade = grouped.entry((position, alone)).or_insert(WholeTrade {
            position,
            legs: Vec::new(),
        });
        trade.legs.push(leg);
    }
    let mut trades: Vec<WholeTrade> = grouped.into_values().collect();
    for trade in &mut trades {
        let entered = |leg: &ViewTrade| (leg.trade.entry_ts, leg.trade.trade_id);
        trade.legs.sort_by_key(entered);
    }
    trades.sort_by_key(|trade| (trade.first().trade.entry_ts, trade.first().trade.trade_id));
    trades
}

pub(crate) struct Listed {
    pub(crate) trades: Vec<WholeTrade>,
    pub(crate) unit: TradeUnit,
    pub(crate) sessions: Option<Sessions>,
}

pub(crate) fn listed(files: &RunFiles<'_>, filter: &TradeFilter) -> Result<Listed, ApiError> {
    let mut viewed: Vec<ViewTrade> = files.view_trades()?.to_vec();
    let sessions = Sessions::of(files.record()?);
    if let Some(sessions) = &sessions {
        sessions.on_trades(&mut viewed);
    }
    Cancelled::of(files.events()?.unwrap_or_default()).on_trades(&mut viewed, files.fills()?);
    let positions = positions_of(files.books(), &viewed);
    let unit = match positions {
        Some(_) => TradeUnit::Positions,
        None => TradeUnit::Legs,
    };
    let mut trades = whole_trades(viewed, positions.as_ref());
    trades.retain(|trade| trade.kept_by(filter));
    Ok(Listed {
        trades,
        unit,
        sessions,
    })
}

fn ordered(trades: &mut [WholeTrade], by: SortBy, descending: bool) {
    match (by, descending) {
        (SortBy::NetPnl, true) => {
            trades.sort_by_key(|trade| (trade.net().is_none(), Reverse(trade.net())))
        }
        (SortBy::NetPnl, false) => trades.sort_by_key(|trade| (trade.net().is_none(), trade.net())),
        (_, true) => trades.reverse(),
        (_, false) => {}
    }
}

fn figures(trades: &[WholeTrade], unit: TradeUnit) -> Value {
    let counted = net_metrics(trades.iter().map(WholeTrade::net).collect());
    json!({
        "trades": counted.trades,
        "legs": trades.iter().map(|trade| trade.legs.len()).sum::<usize>(),
        "trades_counted": unit,
        "win_rate": counted.win_rate,
        "avg_win": counted.avg_win,
        "avg_loss": counted.avg_loss,
    })
}

fn row_of(trade: &WholeTrade) -> Value {
    let first = &trade.first().trade;
    let legs = || trade.legs.iter();
    let exit_ts = trade.exit_ts();
    let held = exit_ts.map(|exit| (exit - first.entry_ts) / MS_PER_SECOND);
    json!({
        "position": trade.position,
        "underlying": first.underlying,
        "entry_ts": first.entry_ts,
        "exit_ts": exit_ts,
        "entry_date": first.entry_date.to_string(),
        "weekday": first.weekday.name(),
        "dte": first.dte,
        "vix_entry_x100": first.vix_entry,
        "exit_reasons": trade.exit_reasons(),
        "holding_seconds": held,
        "gross_pnl_paise": sum(legs().map(|leg| leg.trade.gross_pnl), 0, i64::checked_add),
        "spread_slippage_paise": sum(
            legs().map(|leg| leg.trade.spread_slippage),
            0,
            i64::checked_add,
        ),
        "charges_nano_paise": rows::nano(sum(
            legs().map(|leg| leg.trade.charges),
            0,
            i128::checked_add,
        )),
        "pct_slippage_nano_paise": rows::nano(sum(
            legs().map(|leg| leg.pct_slippage),
            0,
            i128::checked_add,
        )),
        "net_pnl_nano_paise": rows::nano(trade.net()),
    })
}

fn with_legs(trade: &WholeTrade, parts: &RowParts<'_>, candles: Option<&ByFill>) -> Value {
    let legs: Vec<Value> = trade
        .legs
        .iter()
        .map(|leg| {
            let row = marked(rows::trade(leg), parts.trade(&leg.trade));
            let row = with_candles(row, &leg.trade, candles);
            with_position(row, trade.position)
        })
        .collect();
    let mut row = marked(row_of(trade), parts.trades(&trade.legs));
    row["legs"] = json!(legs);
    row
}

pub(crate) fn parts_of(trades: &[WholeTrade], parts: &RowParts<'_>) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = Vec::new();
    for part in trades.iter().flat_map(|trade| parts.trades(&trade.legs)) {
        if !found.contains(&part) {
            found.push(part);
        }
    }
    found
}

pub async fn positions(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<TradesQuery>,
) -> Result<Json<Value>, ApiError> {
    let opened = opened(&state, &signed, id, query.adjustment.as_deref()).await?;
    let mut problems = Vec::new();
    let filter = filters::trade_filter(&query.asked(), &mut problems);
    let (by, descending) =
        filters::whole_sort_of(query.sort.as_deref(), query.order.as_deref(), &mut problems);
    let paged = filters::paged(query.limit, query.cursor.as_deref(), &mut problems);
    checked(problems)?;
    let files = RunFiles::new(&opened);
    let Listed {
        mut trades,
        unit,
        sessions,
    } = listed(&files, &filter)?;
    let metrics = figures(&trades, unit);
    let parts = RowParts::new(files.fills()?);
    let unpriced = trades.iter().filter(|trade| trade.net().is_none()).count();
    let unknown = json!({ "parts": parts_of(&trades, &parts), "trades": unpriced });
    let candles = candles_of(&opened)?;
    ordered(&mut trades, by, descending);
    let total = trades.len();
    let (items, next_cursor) = paged.take(trades);
    let items: Vec<Value> = items
        .iter()
        .map(|trade| with_legs(trade, &parts, candles.as_ref()))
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

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/whole_trades.rs"]
pub(super) mod tests;
