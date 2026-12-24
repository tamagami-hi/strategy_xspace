use super::view::Run;
use crate::costs::charges::{Charged, Tables, Trade, charge};
use crate::costs::units::{E18, NANO, ceil_div};
use crate::exchange::Exchange;
use crate::instrument::Kind;
use crate::results::fills::{Fill, Side};
use crate::results::floors::{FillFloor, SaleFloors};
use crate::results::settings::SlippageScope;
use crate::tables::InstrumentKind;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percentage {
    pub ppb: i64,
    pub scope: SlippageScope,
}

pub fn in_scope(scope: SlippageScope, fill: &Fill) -> bool {
    if fill.is_settlement() {
        return false;
    }
    match scope {
        SlippageScope::EveryFill => true,
        SlippageScope::EntryOnly => fill.opens,
        SlippageScope::ExitOnly => !fill.opens,
    }
}

pub fn sale_floor(fill: &Fill, kind: InstrumentKind, floors: &SaleFloors) -> Option<i64> {
    floors.floor(fill, kind)
}

pub fn fill_tick(fill: &Fill, kind: InstrumentKind, floors: &SaleFloors) -> Option<i64> {
    floors.tick_of(fill, kind)
}

pub fn floored_cost_nano(fill: &Fill, percentage: Percentage, tick: Option<i64>) -> i128 {
    if !in_scope(percentage.scope, fill) {
        return 0;
    }
    let price = i128::from(fill.fill_price) * NANO;
    let moved = floored_price_nano(fill, percentage.ppb, tick);
    let per_unit = match fill.side {
        Side::Sell => price - moved,
        Side::Buy => moved - price,
    };
    per_unit * i128::from(fill.quantity)
}

pub fn pct_cost_paise(
    fills: &[Fill],
    percentage: Percentage,
    ticks: &BTreeMap<u32, FillFloor>,
) -> Option<i64> {
    let nano = fills.iter().map(|fill| {
        let tick = ticks.get(&fill.fill_id).map(|recorded| recorded.tick_paise);
        floored_cost_nano(fill, percentage, tick)
    });
    i64::try_from(ceil_div(nano.sum(), NANO)).ok()
}

pub fn moved_price_nano(fill: &Fill, ppb: i64) -> i128 {
    floored_price_nano(fill, ppb, None)
}

pub fn floored_price_nano(fill: &Fill, ppb: i64, tick: Option<i64>) -> i128 {
    let price = i128::from(fill.fill_price);
    if fill.is_settlement() || ppb == 0 {
        return price * NANO;
    }
    let step = tick.map(|tick| i128::from(tick) * NANO);
    match fill.side {
        Side::Sell => {
            let moved = price * (NANO - i128::from(ppb));
            let ticked = step.map_or(moved, |step| moved.div_euclid(step) * step);
            let option = matches!(fill.key.kind(), Kind::Opt | Kind::Sopt);
            let floor = tick.filter(|_| option);
            let floor = floor.map(|tick| i128::from(tick).min(price) * NANO);
            floor.map_or(ticked, |floor| ticked.max(floor))
        }
        Side::Buy => {
            let moved = price * (NANO + i128::from(ppb));
            step.map_or(moved, |step| -(-moved).div_euclid(step) * step)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub kind: InstrumentKind,
    pub pct_nano: Option<i128>,
    pub charged: Option<Charged>,
}

impl Booked {
    pub fn brokerage_floor(&self) -> bool {
        self.charged.as_ref().is_some_and(Charged::brokerage_floor)
    }
}

impl Run<'_> {
    pub(crate) fn charged_on(&self, fill: &Fill) -> Exchange {
        match fill.key.kind() {
            Kind::Sfut => fill.key.venue(),
            _ => self.exchange,
        }
    }
}

pub fn trade_kind(
    trade: &crate::results::trades::Trade,
    exit: Option<&Fill>,
    run: InstrumentKind,
) -> InstrumentKind {
    let equity = matches!(
        run,
        InstrumentKind::EquityIntraday | InstrumentKind::EquityDelivery
    );
    let stock = equity
        || matches!(
            run,
            InstrumentKind::StockFuture | InstrumentKind::StockOption
        );
    let closed_on_entry_day =
        exit.is_some_and(|exit| exit.date == trade.entry_date && !exit.unfilled_at_close);
    match (trade.option_type, trade.expiry) {
        (Some(_), _) if stock => InstrumentKind::StockOption,
        (Some(_), _) => InstrumentKind::IndexOption,
        (None, Some(_)) if equity => InstrumentKind::StockFuture,
        (None, None) if equity && closed_on_entry_day => InstrumentKind::EquityIntraday,
        _ => run,
    }
}

pub fn book(
    fill: &Fill,
    percentage: Option<Percentage>,
    tables: &Tables<'_>,
    exchange: Exchange,
    kind: InstrumentKind,
    tick: Option<i64>,
) -> Booked {
    if fill.is_settlement() {
        return Booked {
            kind,
            pct_nano: percentage.map(|_| 0),
            charged: (!fill.unfilled_at_close).then(|| stored_settlement(fill)),
        };
    }
    let moved = percentage.filter(|percentage| in_scope(percentage.scope, fill));
    let price_nano = match moved {
        Some(percentage) => floored_price_nano(fill, percentage.ppb, tick),
        None => i128::from(fill.fill_price) * NANO,
    };
    let pct_nano = percentage.map(|percentage| floored_cost_nano(fill, percentage, tick));
    let charged = (!fill.unfilled_at_close).then(|| {
        charge(
            tables,
            &Trade {
                date: fill.date,
                exchange,
                kind,
                side: fill.side,
                price_nano,
                quantity: fill.quantity,
            },
        )
    });
    Booked {
        kind,
        pct_nano,
        charged,
    }
}

fn stored_settlement(fill: &Fill) -> Charged {
    let names = [
        "stt",
        "stt_on_exercise",
        "exchange_txn",
        "sebi_fee",
        "stamp_duty",
        "ipft",
        "clearing",
        "brokerage",
        "gst",
    ];
    let unknown = names
        .into_iter()
        .zip(fill.charges.each())
        .filter(|(_, part)| part.is_none())
        .map(|(name, _)| name)
        .collect();
    Charged {
        components: fill.charges,
        exact_e27: fill.charges.total().and_then(|nano| nano.checked_mul(E18)),
        unknown,
        unverified: false,
        rows: Vec::new(),
        brokerage_row: None,
        brokerage_slicing: None,
    }
}

pub fn fill_kinds(
    trades: &[crate::results::trades::Trade],
    by_id: &BTreeMap<u32, &Fill>,
    run: InstrumentKind,
) -> BTreeMap<u32, InstrumentKind> {
    trades
        .iter()
        .flat_map(|trade| {
            let exit = trade.exit_fill_id.and_then(|id| by_id.get(&id).copied());
            let kind = trade_kind(trade, exit, run);
            [Some(trade.entry_fill_id), trade.exit_fill_id]
                .into_iter()
                .flatten()
                .map(move |fill| (fill, kind))
        })
        .collect()
}

pub fn kept_ticks(
    fills: &[&Fill],
    kinds: &BTreeMap<u32, InstrumentKind>,
    run: InstrumentKind,
    floors: &SaleFloors,
) -> BTreeMap<u32, i64> {
    fills
        .iter()
        .filter_map(|fill| {
            let kind = kinds.get(&fill.fill_id).copied().unwrap_or(run);
            Some((fill.fill_id, fill_tick(fill, kind, floors)?))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/slippage.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/slippage_kind.rs"]
mod equity_kind;
