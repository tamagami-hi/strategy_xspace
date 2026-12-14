use crate::replay::book::{Instrument, ManualBook};
use crate::replay::refusal::kind_words;
use serde_json::{Value, json};
use ssp_core::costs::brokerage::Plan;
use ssp_core::costs::charges::{Tables, Trade, charge};
use ssp_core::costs::day::DayCharges;
use ssp_core::costs::freeze::{FreezeRow, Freezes};
use ssp_core::costs::units::NANO;
use ssp_core::exchange::Exchange;
use ssp_core::results::fills::Side;
use ssp_core::tables::{BrokeragePlanRow, ChargeRow, InstrumentKind};
use time::Date;

const BROKERAGE: &str = "brokerage";
const GST: &str = "gst";
const NO_EXCHANGE: &str = "the underlying has no exchange classified";
const NO_KIND: &str = "a contract's kind is not known";
const TOO_LARGE: &str = "an order's quantity is more than the book counts";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookPlan {
    pub id: i64,
    pub name: String,
    pub rows: Vec<BrokeragePlanRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Charging {
    pub plan: Option<BookPlan>,
    pub freezes: Vec<FreezeRow>,
}

pub struct ChargeMarket<'a> {
    pub date: Date,
    pub underlying: &'a str,
    pub exchange: Option<Exchange>,
    pub charges: &'a [ChargeRow],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookCharges {
    pub paise: Option<i64>,
    pub unknown: Vec<String>,
    pub unverified: bool,
    pub brokerage_floor: bool,
}

struct Filled {
    second: u64,
    instrument: Instrument,
    side: Side,
    price_paise: i64,
    quantity: Option<i64>,
}

fn fills_of(book: &ManualBook) -> Vec<Filled> {
    let each = book.legs().iter().flat_map(|leg| {
        let entry = Filled {
            second: leg.entry_second,
            instrument: leg.instrument,
            side: leg.side,
            price_paise: leg.entry_paise,
            quantity: leg.lots.checked_mul(i64::from(leg.lot.size)),
        };
        let exits = leg.exits.iter().map(|exit| Filled {
            second: exit.second,
            instrument: leg.instrument,
            side: leg.side.opposite(),
            price_paise: exit.price_paise,
            quantity: exit.lots.checked_mul(i64::from(leg.lot.size)),
        });
        std::iter::once(entry).chain(exits)
    });
    each.collect()
}

fn orders_of(book: &ManualBook) -> Vec<Filled> {
    let mut orders: Vec<Filled> = Vec::new();
    for fill in fills_of(book) {
        let same = orders.iter_mut().find(|order| {
            (
                order.second,
                order.instrument,
                order.side,
                order.price_paise,
            ) == (fill.second, fill.instrument, fill.side, fill.price_paise)
        });
        match same {
            Some(order) => {
                order.quantity = order
                    .quantity
                    .zip(fill.quantity)
                    .and_then(|(held, more)| held.checked_add(more));
            }
            None => orders.push(fill),
        }
    }
    orders
}

struct Unknown<'p> {
    plan: Option<&'p BookPlan>,
    brokerage: bool,
    kind: InstrumentKind,
    date: Date,
}

fn cause(part: &str, unknown: &Unknown<'_>) -> String {
    let (kind, date) = (kind_words(unknown.kind), unknown.date);
    match (part, unknown.plan, unknown.brokerage) {
        (BROKERAGE, Some(plan), _) => format!(
            "{BROKERAGE}: {} has no row in force for {kind} on {date}",
            plan.name
        ),
        (GST, _, true) => format!("{GST}: unknown with the brokerage it is charged on"),
        (part, _, _) => format!("{part}: no rate is in force for {kind} on {date}"),
    }
}

fn noted(unknown: &mut Vec<String>, words: String) {
    if !unknown.contains(&words) {
        unknown.push(words);
    }
}

pub fn charges_of(
    book: &ManualBook,
    market: &ChargeMarket<'_>,
    charging: &Charging,
    kind_of: impl Fn(&Instrument) -> Option<InstrumentKind>,
) -> BookCharges {
    let mut unknown = Vec::new();
    let mut unverified = false;
    let mut brokerage_floor = false;
    let Some(exchange) = market.exchange else {
        noted(&mut unknown, NO_EXCHANGE.to_string());
        return BookCharges {
            paise: None,
            unknown,
            unverified,
            brokerage_floor,
        };
    };
    let plan = charging.plan.as_ref();
    let tables = Tables {
        charges: market.charges,
        plan: plan.map(|plan| Plan {
            name: &plan.name,
            rows: &plan.rows,
            freezes: Freezes::of(market.underlying, &charging.freezes),
        }),
    };
    let mut day = DayCharges::default();
    let mut known = true;
    for order in orders_of(book) {
        let (Some(kind), Some(quantity)) = (kind_of(&order.instrument), order.quantity) else {
            let words = match order.quantity {
                None => TOO_LARGE,
                Some(_) => NO_KIND,
            };
            noted(&mut unknown, words.to_string());
            known = false;
            continue;
        };
        let trade = Trade {
            date: market.date,
            exchange,
            kind,
            side: order.side,
            price_nano: i128::from(order.price_paise) * NANO,
            quantity,
        };
        let charged = charge(&tables, &trade);
        unverified |= charged.unverified;
        brokerage_floor |= charged.brokerage_floor();
        let why = Unknown {
            plan,
            brokerage: charged.unknown.contains(&BROKERAGE),
            kind,
            date: market.date,
        };
        for part in &charged.unknown {
            noted(&mut unknown, cause(part, &why));
        }
        day.add(exchange, kind, &charged);
    }
    BookCharges {
        paise: day.total_paise().filter(|_| known),
        unknown,
        unverified,
        brokerage_floor,
    }
}

pub fn charges_view(charging: &Charging, charges: &BookCharges, total: Option<i64>) -> Value {
    let plan = charging.plan.as_ref();
    let net = total
        .zip(charges.paise)
        .and_then(|(total, charged)| total.checked_sub(charged));
    json!({
        "plan_id": plan.map(|plan| plan.id),
        "plan": plan.map(|plan| plan.name.as_str()),
        "charges_paise": charges.paise,
        "net_paise": net,
        "unknown": charges.unknown,
        "unverified": charges.unverified,
        "brokerage_at_least": charges.brokerage_floor,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/book_charges.rs"]
mod tests;
