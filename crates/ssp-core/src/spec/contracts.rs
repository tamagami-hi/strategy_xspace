use super::document::{
    Action, Document, Entry, FutureSlot, Instrument, Leg, SelectionPrice, StrategyType, Underlying,
};
use super::floor::above_floor;
use super::hedge::is_hedge;
use super::levels::{side_of, watched};
use super::strategy::Strategy;
use super::strike::{Selecting, Unresolved, chain_side, selection_price, strike_position};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg as MatrixLeg;
use crate::costs::lots::{Lot, lot_size};
use crate::instrument::{InstrumentKey, KeyError};
use crate::sim::quote::{Instrument as Resolved, Quote, Quotes};
use crate::tables::{InstrumentKind, rate_in_force};
use crate::view::{Holds, View};
use time::Date;

pub(super) type Found = (Resolved, Lot, Option<i64>, Option<u32>);

pub(super) fn selected(quote: &Quote, price: SelectionPrice) -> Option<i64> {
    match price {
        SelectionPrice::Ltp => quote.ltp,
        SelectionPrice::Mid => quote
            .bid
            .zip(quote.ask)
            .filter(|(bid, ask)| ask >= bid)
            .and_then(|(bid, ask)| bid.checked_add(ask).map(|sum| sum / 2)),
    }
}

pub(super) fn fresh<D: Holds>(view: &View<D>, document: &Document, second: u64) -> bool {
    let needs = |matrix: bool| {
        document
            .every_leg()
            .any(|leg| matches!(leg.instrument, Instrument::Option { .. }) != matrix)
    };
    let kind = match document.underlying {
        Underlying::Index { .. } => MatrixKind::IndexFno,
        Underlying::Stock { .. } => MatrixKind::Stocks,
    };
    (!needs(false) || view.at(second).is_some())
        && (!needs(true) || view.matrix_at(kind, second).is_some())
}

impl Strategy<'_> {
    fn matrix_source(&self) -> (MatrixKind, &String) {
        match &self.rules.document.underlying {
            Underlying::Index { name } => (MatrixKind::IndexFno, name),
            Underlying::Stock { symbol } => (MatrixKind::Stocks, symbol),
        }
    }

    fn instrument(
        &self,
        key: Result<InstrumentKey, KeyError>,
        intraday: bool,
    ) -> Result<Resolved, Unresolved> {
        let key = key.map_err(Unresolved::Key)?;
        Resolved::new(key, intraday).ok_or(Unresolved::NotListed)
    }

    pub(super) fn future_at<D: Holds>(
        &self,
        view: &View<D>,
        slot: FutureSlot,
        second: u64,
    ) -> Result<(Resolved, Date, Option<u32>), Unresolved> {
        let (kind, symbol) = self.matrix_source();
        let snapshot = view.matrix_at(kind, second).ok_or(Unresolved::NoPrice)?;
        let row = snapshot.row_of(symbol).ok_or(Unresolved::NotListed)?;
        let slot = match slot {
            FutureSlot::Current => MatrixLeg::FutCurrent,
            FutureSlot::Mid => MatrixLeg::FutMid,
            FutureSlot::Far => MatrixLeg::FutFar,
        };
        let expiry = snapshot.expiry(row, slot).ok_or(Unresolved::NotListed)?;
        let key = snapshot.key(row, slot).ok_or(Unresolved::NotListed)?;
        let resolved = self.instrument(key, false)?;
        Ok((resolved, expiry, snapshot.lot_size(row, slot)))
    }

    pub(super) fn resolve<D: Holds>(
        &mut self,
        view: &View<D>,
        leg: &Leg,
        action: Action,
        second: u64,
    ) -> Result<Found, Unresolved> {
        let (contract, lot, header_lot) = match leg.instrument {
            Instrument::Option { side } => {
                self.open_bar_close(view);
                let snapshot = match self.bar_close_snapshot() {
                    Some(closed) => closed,
                    None => view.at(second),
                };
                let snapshot = snapshot.ok_or(Unresolved::NoPrice)?;
                let snapshot = snapshot.with_atm_spot(self.atm_spot);
                let strike = leg.strike.as_ref().ok_or(Unresolved::NoStrike)?;
                let selecting = Selecting {
                    price: self.rules.document.selection_price,
                    rates: self.rules.risk_free_rates,
                    sessions: self.rules.sessions,
                    wing: is_hedge(self.rules.document, &leg.id),
                    candle: self.candle_read(view),
                };
                let position = strike_position(&snapshot, &strike.rule, side, &selecting)?;
                if strike.reads_delta() && selecting.candle.is_none() {
                    let used = rate_in_force(selecting.rates, self.rules.date);
                    self.risk_free_rate.set(used.map(|row| row.id));
                }
                let chain = chain_side(side);
                let price = selection_price(
                    &snapshot,
                    chain,
                    position,
                    self.rules.document.selection_price,
                )
                .ok_or(Unresolved::NoPrice)?;
                above_floor(strike, snapshot.strikes()[position], price)?;
                let resolved = self.instrument(snapshot.key(chain, position), false)?;
                (resolved, self.rules.lot.ok_or(Unresolved::NoLotSize)?, None)
            }
            Instrument::Future { slot } => {
                let (resolved, expiry, header_lot) = self.future_at(view, slot, second)?;
                let (kind, symbol) = self.matrix_source();
                let charge_kind = if kind == MatrixKind::Stocks {
                    InstrumentKind::StockFuture
                } else {
                    InstrumentKind::IndexFuture
                };
                let lot = lot_size(self.rules.lot_sizes, symbol, charge_kind, expiry)
                    .ok_or(Unresolved::NoLotSize)?;
                (resolved, lot, header_lot)
            }
            Instrument::Equity => {
                let Underlying::Stock { symbol } = &self.rules.document.underlying else {
                    return Err(Unresolved::NotListed);
                };
                let snapshot = view
                    .matrix_at(MatrixKind::Stocks, second)
                    .ok_or(Unresolved::NoPrice)?;
                let row = snapshot.row_of(symbol).ok_or(Unresolved::NotListed)?;
                let key = snapshot
                    .key(row, MatrixLeg::Spot)
                    .ok_or(Unresolved::NotListed)?;
                let intraday = self.rules.document.strategy_type == StrategyType::Intraday;
                let resolved = self.instrument(key, intraday)?;
                let lot = lot_size(
                    self.rules.lot_sizes,
                    symbol,
                    InstrumentKind::Equity,
                    self.rules.date,
                )
                .ok_or(Unresolved::NoLotSize)?;
                (resolved, lot, snapshot.lot_size(row, MatrixLeg::Spot))
            }
        };
        let quote = Quotes::held_at(view, &contract, second, side_of(action));
        let quote = quote.ok_or(Unresolved::NoPrice)?;
        selected(&quote, self.rules.document.selection_price).ok_or(Unresolved::NoPrice)?;
        leg.lots
            .literal()
            .and_then(|lots| i32::try_from(lots).ok())
            .ok_or(Unresolved::TooManyLots)?;
        let watched_price = watched(&quote, leg.risk.check_on, action);
        let notes = matches!(self.rules.document.entry, Entry::OverallMomentum { .. });
        if (leg.momentum.is_some() || notes) && watched_price.is_none() {
            return Err(Unresolved::NoPrice);
        }
        Ok((contract, lot, watched_price, header_lot))
    }
}
