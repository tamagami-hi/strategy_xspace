use crate::http::error::ApiError;
use crate::replay::attach_candles::day_not_backtestable;
use crate::replay::attached::Attached;
use crate::replay::day::ReplayDay;
use crate::replay::futures::Futures;
use crate::replay::manual::ManualRows;
use ssp_core::backtest::matrix::name;
use ssp_core::backtest::session::exchange;
use ssp_core::backtest::stood_in::{contracts_on, kinds_charged, without_a_lot};
use ssp_core::splits::StockSplit;
use ssp_core::stand_ins::{OnADay, StandIns};
use ssp_core::tables::InstrumentKind;
use time::Date;

type Contracts = Vec<(InstrumentKind, Date)>;

fn chain_expiry(day: &ReplayDay) -> Option<Date> {
    match day {
        ReplayDay::Chain(chain) => Some(chain.expiry_date()),
        ReplayDay::Candles(candles) if candles.has_chain() => candles.expiry(),
        ReplayDay::Candles(_) | ReplayDay::Stock(_) => None,
    }
}

fn followed(attached: &Attached, day: &ReplayDay) -> Contracts {
    let document = &attached.document;
    match (&attached.candle, day) {
        (Some(candle), _) => contracts_on(document, &candle.day),
        (None, ReplayDay::Stock(stock)) => contracts_on(document, &stock.days()),
        (None, day) => {
            let kind = InstrumentKind::option_on(document.underlying.kind());
            let expiry = chain_expiry(day).into_iter();
            expiry.map(|expiry| (kind, expiry)).collect()
        }
    }
}

pub(crate) fn attached_with_stand_ins(
    mut attached: Attached,
    day: &ReplayDay,
) -> Result<Attached, ApiError> {
    let contracts = followed(&attached, day);
    let asked = OnADay {
        underlying: name(&attached.document),
        exchange: exchange(&attached.document).map_err(ApiError::internal)?,
        date: day.date(),
        lot_sizes: &attached.lot_sizes,
        charges: &attached.charges,
        splits: &attached.split_rows,
    };
    let found = asked.stand_ins(&contracts, &kinds_charged(&attached.document));
    if let Some(unscaled) = without_a_lot(&found.no_lot, &contracts) {
        return Err(day_not_backtestable(&[unscaled.into()]));
    }
    if !found.is_empty() {
        attached.lot_sizes = found.lot_rows(&attached.lot_sizes);
        attached.charges = found.charge_rows(&attached.charges);
        let sentences = found.sentences(name(&attached.document));
        attached.labels.extend(sentences);
    }
    Ok(attached)
}

pub(crate) fn manual_with_stand_ins(
    mut rows: ManualRows,
    day: &ReplayDay,
    splits: &[StockSplit],
) -> ManualRows {
    let Some(exchange) = rows.exchange else {
        return rows;
    };
    let option = InstrumentKind::option_on(rows.kind);
    let future = InstrumentKind::future_on(rows.kind);
    let futures = match &rows.futures {
        Futures::Held(tape) => tape.expiries(),
        Futures::Missing(_) => Vec::new(),
    };
    let options = chain_expiry(day).map(|expiry| (option, expiry));
    let futures = futures.into_iter().map(|expiry| (future, expiry));
    let contracts: Contracts = options.into_iter().chain(futures).collect();
    let mut kinds: Vec<InstrumentKind> = contracts.iter().map(|(kind, _)| *kind).collect();
    kinds.dedup();
    let asked = OnADay {
        underlying: &rows.underlying,
        exchange,
        date: rows.date,
        lot_sizes: &rows.lot_sizes,
        charges: &rows.charges,
        splits,
    };
    let found = StandIns {
        no_lot: Vec::new(),
        ..asked.stand_ins(&contracts, &kinds)
    };
    rows.stand_ins = found.sentences(&rows.underlying);
    rows.lot_sizes = found.lot_rows(&rows.lot_sizes);
    rows.charges = found.charge_rows(&rows.charges);
    rows
}
