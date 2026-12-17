use crate::replay::book::{Exit, Instrument, Leg, ManualBook, Order, Placed, side_name};
use crate::replay::grid::MILLIS;
use crate::replay::refusal::clock;
use serde_json::{Value, json};
use ssp_core::instrument::InstrumentKey;

pub const FORMAT: &str = "ssp-manual-book";
pub const VERSION: u32 = 1;
pub const STALE_AFTER_SECONDS: u64 = 5;

pub fn instrument_view(
    instrument: &Instrument,
    underlying: &str,
    key: Option<&InstrumentKey>,
) -> Value {
    json!({
        "key": key.map(ToString::to_string),
        "underlying": underlying,
        "kind": instrument.kind(),
        "expiry": instrument.expiry.to_string(),
        "strike_paise": instrument.strike_paise(),
    })
}

fn exit_view(leg: &Leg, exit: &Exit) -> Value {
    json!({
        "reason": exit.reason.name(),
        "ts": exit.second * MILLIS,
        "lots": exit.lots,
        "quantity": leg.quantity(exit.lots),
        "price_paise": exit.price_paise,
        "realised_paise": leg.pnl_at(exit.price_paise, exit.lots),
    })
}

fn leg_view(leg: &Leg, price: Option<i64>) -> Value {
    let open = leg.open_lots();
    let exits: Vec<Value> = leg.exits.iter().map(|exit| exit_view(leg, exit)).collect();
    json!({
        "id": leg.id,
        "instrument": instrument_view(&leg.instrument, leg.key.name(), Some(&leg.key)),
        "key": leg.key.to_string(),
        "side": side_name(leg.side),
        "lots": open,
        "entered_lots": leg.lots,
        "lot_size": leg.lot.size,
        "lot_size_verified": leg.lot.verified,
        "quantity": leg.quantity(open),
        "entry_paise": leg.entry_paise,
        "entry_ts": leg.entry_second * MILLIS,
        "ltp_paise": price,
        "mtm_paise": leg.mtm(price),
        "exits": exits,
        "realised_paise": leg.realised(),
        "made_by": leg.made_by.map(|made| json!({ "leg": made.root, "reentry": made.reentry })),
    })
}

pub fn book_view(
    book: &ManualBook,
    second: u64,
    price_of: impl Fn(&Instrument) -> Option<i64>,
) -> Value {
    let legs: Vec<Value> = book
        .legs()
        .iter()
        .map(|leg| leg_view(leg, price_of(&leg.instrument)))
        .collect();
    json!({
        "ts": second * MILLIS,
        "legs": legs,
        "realised_paise": book.realised(),
        "unrealised_paise": book.unrealised(&price_of),
        "total_paise": book.total(&price_of),
    })
}

fn exported_leg(leg: &Leg) -> Value {
    let exits: Vec<Value> = leg
        .exits
        .iter()
        .map(|exit| {
            json!({
                "ts": exit.second * MILLIS,
                "lots": exit.lots,
                "price_paise": exit.price_paise,
            })
        })
        .collect();
    json!({
        "instrument": instrument_view(&leg.instrument, leg.key.name(), Some(&leg.key)),
        "side": side_name(leg.side),
        "lots": leg.lots,
        "entry_paise": leg.entry_paise,
        "entry_ts": leg.entry_second * MILLIS,
        "exits": exits,
    })
}

pub struct Exported<'a> {
    pub underlying: &'a str,
    pub date: time::Date,
    pub second: u64,
}

pub fn export_view(book: &ManualBook, exported: &Exported<'_>) -> Value {
    let legs: Vec<Value> = book.legs().iter().map(exported_leg).collect();
    json!({
        "format": FORMAT,
        "version": VERSION,
        "underlying": exported.underlying,
        "date": exported.date.to_string(),
        "ts": exported.second * MILLIS,
        "legs": legs,
    })
}

pub struct Filled<'a> {
    pub order: &'a Order,
    pub placed: &'a Placed,
    pub second: u64,
    pub price_paise: i64,
    pub price_ms: u64,
}

fn price_warning(age: u64, priced: u64) -> Option<String> {
    (age > STALE_AFTER_SECONDS).then(|| {
        format!(
            "the price is {age} s old, from {}, more than {STALE_AFTER_SECONDS} s before the order",
            clock(priced)
        )
    })
}

pub fn fill_view(filled: &Filled<'_>, book: Value) -> Value {
    let order = filled.order;
    let priced = filled.price_ms / MILLIS;
    let age = filled.second.saturating_sub(priced);
    let closed: Vec<Value> = filled
        .placed
        .closed
        .iter()
        .map(|closed| {
            json!({
                "leg": closed.leg,
                "lots": closed.lots,
                "realised_paise": closed.realised_paise,
            })
        })
        .collect();
    json!({
        "ts": filled.second * MILLIS,
        "price_ts": filled.price_ms,
        "price_age_seconds": age,
        "price_warning": price_warning(age, priced),
        "instrument": instrument_view(&order.instrument, order.key.name(), Some(&order.key)),
        "key": order.key.to_string(),
        "side": side_name(order.side),
        "lots": order.lots,
        "quantity": order.lots * i64::from(order.lot.size),
        "price_paise": filled.price_paise,
        "closed": closed,
        "opened_leg": filled.placed.opened,
        "book": book,
    })
}

fn signed(leg: &Leg, lots: i64) -> i64 {
    i64::from(leg.side.sign()) * leg.quantity(lots)
}

pub fn positions_view(book: &ManualBook, price_of: impl Fn(&Instrument) -> Option<i64>) -> Value {
    let open = book.legs().iter().filter(|leg| leg.open_lots() > 0);
    let rows: Vec<Value> = open
        .map(|leg| {
            let price = price_of(&leg.instrument);
            json!({
                "leg": leg.id,
                "key": leg.key.to_string(),
                "qty": signed(leg, leg.open_lots()),
                "avg_paise": leg.entry_paise,
                "ltp_paise": price,
                "pnl_paise": leg.mtm(price),
            })
        })
        .collect();
    Value::Array(rows)
}

pub fn closed_view(book: &ManualBook) -> Value {
    let each = book.legs().iter().flat_map(|leg| {
        leg.exits.iter().map(move |exit| {
            json!({
                "leg": leg.id,
                "key": leg.key.to_string(),
                "qty": signed(leg, exit.lots),
                "entry_ts": leg.entry_second * MILLIS,
                "entry_paise": leg.entry_paise,
                "exit_ts": exit.second * MILLIS,
                "exit_paise": exit.price_paise,
                "reason": exit.reason.name(),
                "pnl_paise": leg.pnl_at(exit.price_paise, exit.lots),
            })
        })
    });
    Value::Array(each.collect())
}

pub fn pnl_view(book: &ManualBook, price_of: impl Fn(&Instrument) -> Option<i64>) -> Value {
    json!({
        "realised_paise": book.realised(),
        "unrealised_paise": book.unrealised(price_of),
        "charges_paise": null,
        "slippage_paise": 0,
        "slippage_pct_paise": null,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/book_view.rs"]
mod tests;
