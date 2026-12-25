use serde_json::{Value, json};
use ssp_core::adjust::curve::ViewPoint;
use ssp_core::costs::freeze::Slicing;
use ssp_core::results::equity::EquityPoint;
use ssp_core::results::events::Event;
use ssp_core::results::fills::{ChargeComponents, Fill, Side};
use ssp_core::results::view::{ViewDay, ViewTrade};
use time::Date;

pub fn nano(value: Option<i128>) -> Value {
    value.map_or(Value::Null, |value| Value::String(value.to_string()))
}

pub fn side(side: Side) -> &'static str {
    match side {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

fn components(charges: &ChargeComponents) -> Value {
    json!({
        "stt": nano(charges.stt),
        "stt_on_exercise": nano(charges.stt_on_exercise),
        "exchange_txn": nano(charges.exchange_txn),
        "sebi_fee": nano(charges.sebi_fee),
        "stamp_duty": nano(charges.stamp_duty),
        "ipft": nano(charges.ipft),
        "clearing": nano(charges.clearing),
        "brokerage": nano(charges.brokerage),
        "gst": nano(charges.gst),
    })
}

pub fn fill(fill: &Fill) -> Value {
    json!({
        "fill_id": fill.fill_id,
        "ts": fill.ts,
        "date": fill.date.to_string(),
        "decision_ts": fill.decision_ts,
        "key": fill.key.to_string(),
        "leg": fill.leg,
        "side": side(fill.side),
        "opens": fill.opens,
        "quantity": fill.quantity,
        "lots": fill.lots,
        "lot_size": fill.lot_size,
        "lot_size_verified": fill.lot_size_verified,
        "fill_price_paise": fill.fill_price,
        "decision_ltp_paise": fill.decision.ltp,
        "decision_bid_paise": fill.decision.bid,
        "decision_ask_paise": fill.decision.ask,
        "spread_slippage_paise": fill.spread_slippage,
        "charges_nano_paise": nano(fill.charges.total()),
        "charge_components_nano_paise": components(&fill.charges),
        "fill_delay_seconds": fill.fill_delay_seconds,
        "filled_at_decision_touch": fill.filled_at_decision_touch,
        "unfilled_at_close": fill.unfilled_at_close,
        "displayed_qty": fill.displayed_qty,
        "exceeded_displayed_qty": fill.exceeded_displayed_qty,
        "settlement_approximate": fill.settlement_approximate,
        "reason": fill.reason.name(),
    })
}

pub fn sliced(mut fill: Value, slicing: Option<&Slicing>) -> Value {
    if let Some(slicing) = slicing {
        fill["brokerage_orders"] = json!(slicing.orders);
        fill["freeze_qty"] = json!(slicing.freeze.map(|freeze| freeze.qty));
    }
    fill
}

pub fn counted_on(mut fill: Value, date: Date, counted: Date) -> Value {
    if counted != date {
        fill["counted_on"] = json!(counted.to_string());
    }
    fill
}

pub fn left_out(mut fill: Value, is_left_out: bool) -> Value {
    if is_left_out {
        fill["left_out"] = json!(true);
    }
    fill
}

pub fn trade(viewed: &ViewTrade) -> Value {
    let trade = &viewed.trade;
    json!({
        "trade_id": trade.trade_id,
        "leg": trade.leg,
        "key": trade.key.to_string(),
        "underlying": trade.underlying,
        "option_type": trade.option_type.map(|option| option.name()),
        "strike_paise": trade.strike,
        "expiry": trade.expiry.map(|date| date.to_string()),
        "dte": trade.dte,
        "entry_ts": trade.entry_ts,
        "exit_ts": trade.exit_ts,
        "entry_date": trade.entry_date.to_string(),
        "weekday": trade.weekday.name(),
        "side": side(trade.side),
        "quantity": trade.quantity,
        "entry_price_paise": trade.entry_price,
        "exit_price_paise": trade.exit_price,
        "gross_pnl_paise": trade.gross_pnl,
        "spread_slippage_paise": trade.spread_slippage,
        "charges_nano_paise": nano(trade.charges),
        "net_pnl_nano_paise": nano(trade.net_pnl),
        "mae_paise": trade.mae,
        "mfe_paise": trade.mfe,
        "holding_seconds": trade.holding_seconds,
        "exit_reason": trade.exit_reason.name(),
        "re_entry_count": trade.re_entry_count,
        "entry_fill_id": trade.entry_fill_id,
        "exit_fill_id": trade.exit_fill_id,
        "vix_entry_x100": trade.vix_entry,
        "pct_slippage_nano_paise": nano(viewed.pct_slippage),
    })
}

pub fn day(viewed: &ViewDay) -> Value {
    let day = &viewed.day;
    json!({
        "date": day.date.to_string(),
        "status": day.status.name(),
        "trades": day.trades,
        "gross_pnl_paise": day.gross_pnl,
        "spread_slippage_paise": day.spread_slippage,
        "charges_paise": day.charges,
        "net_pnl_paise": day.net_pnl,
        "max_open_profit_paise": day.max_open_profit,
        "max_open_loss_paise": day.max_open_loss,
        "max_profit_ts": day.max_profit_ts,
        "max_loss_ts": day.max_loss_ts,
        "dte_nearest": day.dte_nearest,
        "weekday": day.weekday.name(),
        "first_entry_ts": day.first_entry_ts,
        "vix_open_x100": day.vix_open,
        "vix_entry_x100": day.vix_entry,
        "vix_close_x100": day.vix_close,
        "regime_labels": day.regime_labels,
        "spot_open_paise": day.spot_open,
        "spot_close_paise": day.spot_close,
        "gaps": day.gaps,
        "data_source": day.data_source.map(|source| source.name()),
        "kept": viewed.kept,
        "removed_by": viewed.removed_by,
        "pct_slippage_paise": viewed.pct_slippage,
    })
}

pub fn point(point: &EquityPoint) -> Value {
    curve_point(point, Some(point.equity))
}

pub fn view_point(view: &ViewPoint) -> Value {
    curve_point(&view.point, view.equity)
}

fn curve_point(point: &EquityPoint, equity: Option<i64>) -> Value {
    json!({
        "ts": point.ts,
        "date": point.date.to_string(),
        "realised_paise": point.realised,
        "unrealised_paise": point.unrealised,
        "equity_paise": equity,
        "open_positions": point.open_positions,
    })
}

pub fn event(event: &Event) -> Value {
    let detail =
        serde_json::from_str(&event.detail).unwrap_or_else(|_| Value::String(event.detail.clone()));
    json!({
        "ts": event.ts,
        "date": event.date.to_string(),
        "kind": event.kind,
        "leg": event.leg,
        "key": event.key.map(|key| key.to_string()),
        "detail": detail,
    })
}
