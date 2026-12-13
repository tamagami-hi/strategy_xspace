use super::view::Run;
use crate::costs::charges::{Charged, Tables, Trade, charge};
use crate::costs::units::{E18, NANO, ceil_div};
use crate::exchange::Exchange;
use crate::results::daily::{DailyRow, DataSource};
use crate::results::fills::{Fill, Side};
use crate::results::settings::SlippageScope;
use crate::sim::fill::option_sale_floor;
use crate::spec::series::DataMode;
use crate::tables::InstrumentKind;
use std::collections::BTreeSet;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OnCandles {
    #[default]
    Never,
    Every,
    Days(BTreeSet<Date>),
}

impl OnCandles {
    pub fn of(every: bool) -> Self {
        match every {
            true => Self::Every,
            false => Self::Never,
        }
    }

    pub fn of_days<'a>(days: impl IntoIterator<Item = &'a DailyRow>) -> Self {
        let walked = days
            .into_iter()
            .filter(|day| day.data_source == Some(DataSource::Candles))
            .map(|day| day.date);
        Self::Days(walked.collect())
    }

    pub fn of_run<'a>(data_mode: &str, days: impl IntoIterator<Item = &'a DailyRow>) -> Self {
        match DataMode::from_name(data_mode) {
            Some(DataMode::Ohlc) => Self::Every,
            Some(DataMode::Hybrid) => Self::of_days(days),
            Some(DataMode::PerSecond) | None => Self::Never,
        }
    }

    pub fn holds(&self, date: Date) -> bool {
        match self {
            Self::Never => false,
            Self::Every => true,
            Self::Days(days) => days.contains(&date),
        }
    }
}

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

pub fn pct_cost_nano(fill: &Fill, percentage: Percentage) -> i128 {
    floored_cost_nano(fill, percentage, None)
}

pub fn sale_floor(fill: &Fill, kind: InstrumentKind, on_candles: bool) -> Option<i64> {
    on_candles
        .then(|| option_sale_floor(fill.side, kind, Some(fill.fill_price)))
        .flatten()
}

pub fn floored_cost_nano(fill: &Fill, percentage: Percentage, floor: Option<i64>) -> i128 {
    if !in_scope(percentage.scope, fill) {
        return 0;
    }
    let price = i128::from(fill.fill_price) * NANO;
    let moved = floored_price_nano(fill, percentage.ppb, floor);
    let per_unit = match fill.side {
        Side::Sell => price - moved,
        Side::Buy => moved - price,
    };
    per_unit * i128::from(fill.quantity)
}

pub fn pct_cost_paise(fills: &[Fill], percentage: Percentage) -> Option<i64> {
    let nano = fills.iter().map(|fill| pct_cost_nano(fill, percentage));
    i64::try_from(ceil_div(nano.sum(), NANO)).ok()
}

pub fn moved_price_nano(fill: &Fill, ppb: i64) -> i128 {
    floored_price_nano(fill, ppb, None)
}

pub fn floored_price_nano(fill: &Fill, ppb: i64, floor: Option<i64>) -> i128 {
    let price = i128::from(fill.fill_price);
    if fill.is_settlement() {
        return price * NANO;
    }
    match fill.side {
        Side::Sell => {
            let moved = price * (NANO - i128::from(ppb));
            floor.map_or(moved, |floor| moved.max(i128::from(floor) * NANO))
        }
        Side::Buy => price * (NANO + i128::from(ppb)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub kind: InstrumentKind,
    pub pct_nano: Option<i128>,
    pub charged: Option<Charged>,
}

impl Run<'_> {
    pub(crate) fn charged_on(&self, fill: &Fill) -> Exchange {
        let elsewhere = self.charged_elsewhere.get(&fill.security_id);
        elsewhere.copied().unwrap_or(self.exchange)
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
    floor: Option<i64>,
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
        Some(percentage) => floored_price_nano(fill, percentage.ppb, floor),
        None => i128::from(fill.fill_price) * NANO,
    };
    let pct_nano = percentage.map(|percentage| floored_cost_nano(fill, percentage, floor));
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
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/slippage.rs"]
mod tests;
