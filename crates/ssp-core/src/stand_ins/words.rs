use super::{ChargeStandIn, LotStandIn, NoLot};
use crate::tables::{ChargeBasis, ChargeComponent, ChargeSide, InstrumentKind};
use time::Date;

const PPB_OF_A_PERCENT: i64 = 10_000_000;
const RATE_PLACES: usize = 7;

fn traded(kind: InstrumentKind) -> &'static str {
    match kind {
        InstrumentKind::IndexOption | InstrumentKind::StockOption => "options",
        InstrumentKind::IndexFuture | InstrumentKind::StockFuture => "futures",
        InstrumentKind::Equity => "shares",
        InstrumentKind::EquityIntraday => "shares within the day",
        InstrumentKind::EquityDelivery => "shares held overnight",
    }
}

fn charged(kind: InstrumentKind) -> String {
    match kind {
        InstrumentKind::IndexOption | InstrumentKind::IndexFuture => {
            format!("index {}", traded(kind))
        }
        InstrumentKind::StockOption | InstrumentKind::StockFuture => {
            format!("stock {}", traded(kind))
        }
        InstrumentKind::Equity
        | InstrumentKind::EquityIntraday
        | InstrumentKind::EquityDelivery => traded(kind).to_string(),
    }
}

fn component(charge: &ChargeStandIn) -> &'static str {
    match charge.component {
        ChargeComponent::Stt => "STT",
        ChargeComponent::SttOnExercise => "STT on exercise",
        ChargeComponent::ExchangeTxn => "exchange charges",
        ChargeComponent::SebiFee => "SEBI fee",
        ChargeComponent::StampDuty => "stamp duty",
        ChargeComponent::Ipft => "IPFT",
        ChargeComponent::Clearing => "clearing",
        ChargeComponent::Gst => "GST",
    }
}

fn percent(rate_ppb: i64) -> String {
    let (whole, part) = (rate_ppb / PPB_OF_A_PERCENT, rate_ppb % PPB_OF_A_PERCENT);
    let text = format!("{whole}.{part:0RATE_PLACES$}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    format!("{trimmed}%")
}

fn rate(charge: &ChargeStandIn) -> String {
    let settles = charge.basis == ChargeBasis::SettlementValue
        && charge.component != ChargeComponent::SttOnExercise;
    let at = if settles { " at settlement" } else { "" };
    let side = match charge.side {
        ChargeSide::Buy => " (buy)",
        ChargeSide::Sell => " (sell)",
        ChargeSide::Both => "",
    };
    let (name, percent) = (component(charge), percent(charge.rate_ppb));
    format!("{name}{at} {percent}{side}")
}

fn its(events: &[String]) -> String {
    let named: Vec<String> = events.iter().map(|one| format!("its {one}")).collect();
    named.join(" and ")
}

fn contracts(from: Date, to: Date) -> String {
    match from == to {
        true => format!("the contract expiring {from}"),
        false => format!("contracts expiring {from} to {to}"),
    }
}

impl LotStandIn {
    pub fn sentence(&self) -> String {
        let (name, kind) = (&self.underlying, traded(self.instrument_kind));
        let (lot, first) = (self.lot_size, self.first_expiry);
        let row = match self.before.is_empty() {
            true => format!("really from the contract expiring {first}"),
            false => format!(
                "really {} from the contract expiring {first}, after {}",
                self.row_lot_size,
                its(&self.before)
            ),
        };
        let served = contracts(self.from, self.to);
        let named = format!("Stand-in lot size: {name} {kind} {lot}, {row}, used for {served}");
        if self.proposed.is_empty() {
            return named;
        }
        let (events, are) = (
            its(&self.proposed),
            match self.proposed.len() {
                1 => "is proposed and not confirmed, so it is not taken off this lot",
                _ => "are proposed and not confirmed, so they are not taken off this lot",
            },
        );
        format!("{named}; {events} {are}")
    }
}

impl NoLot {
    pub fn sentence(&self) -> String {
        let (name, kind) = (&self.underlying, traded(self.instrument_kind));
        let named = contracts(self.from, self.to);
        let why = self.why();
        format!(
            "No lot size for {name} {kind}, {named}: {why}, so every day that trades one of them is left out too"
        )
    }

    pub fn why(&self) -> String {
        format!(
            "the first one entered, from the contract expiring {}, cannot be carried back over its {}",
            self.first_expiry, self.before
        )
    }
}

pub(super) fn charge_sentences(underlying: &str, charges: &[ChargeStandIn]) -> Vec<String> {
    let mut groups: Vec<Vec<&ChargeStandIn>> = Vec::new();
    for charge in charges {
        let key = |one: &ChargeStandIn| {
            let named = (one.exchange, one.instrument_kind);
            (named, one.effective_from, one.from, one.to)
        };
        match groups.iter_mut().find(|held| key(held[0]) == key(charge)) {
            Some(held) => held.push(charge),
            None => groups.push(vec![charge]),
        }
    }
    let each = groups.iter();
    each.map(|held| charge_sentence(underlying, held)).collect()
}

fn charge_sentence(underlying: &str, held: &[&ChargeStandIn]) -> String {
    let first = held[0];
    let charges = if held.len() == 1 { "charge" } else { "charges" };
    let (exchange, kind) = (first.exchange.name(), charged(first.instrument_kind));
    let served = match first.from == first.to {
        true => format!("the day {}", first.from),
        false => format!("the days {} to {}", first.from, first.to),
    };
    let rates: Vec<String> = held.iter().map(|charge| rate(charge)).collect();
    format!(
        "Stand-in {charges}: {underlying}, {exchange} {kind}, really from {}, used for {served}: {}",
        first.effective_from,
        rates.join(", ")
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/stand_ins/words.rs"]
mod tests;
