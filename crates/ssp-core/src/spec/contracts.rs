use super::document::{
    Action, Document, Entry, FutureSlot, Instrument, Leg, OptionSide, SelectionPrice, StrategyType,
    Underlying,
};
use super::hedge::is_hedge;
use super::levels::{side_of, watched};
use super::strategy::Strategy;
use super::strike::{Selecting, Unresolved, chain_side, selection_price, strike_position};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg as MatrixLeg;
use crate::costs::lots::{Lot, lot_size};
use crate::results::trades::OptionType;
use crate::sim::quote::{Contract, Instrument as Resolved, Quotes};
use crate::tables::{InstrumentKind, rate_in_force};
use crate::view::{Holds, View};
use time::Date;

pub(super) type Found = (Resolved, Lot, Option<i64>);

pub(super) fn fresh<D: Holds>(view: &View<'_, D>, document: &Document, second: u64) -> bool {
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

    pub(super) fn future_at<D: Holds>(
        &self,
        view: &View<'_, D>,
        slot: FutureSlot,
        second: u64,
    ) -> Result<(Resolved, Date), Unresolved> {
        let (kind, symbol) = self.matrix_source();
        let snapshot = view.matrix_at(kind, second).ok_or(Unresolved::NoPrice)?;
        let row = snapshot.row_of(symbol).ok_or(Unresolved::NotListed)?;
        let slot = match slot {
            FutureSlot::Current => MatrixLeg::FutCurrent,
            FutureSlot::Mid => MatrixLeg::FutMid,
            FutureSlot::Far => MatrixLeg::FutFar,
        };
        let expiry = snapshot.expiry(row, slot).ok_or(Unresolved::NotListed)?;
        let security_id = snapshot
            .security_id(row, slot)
            .ok_or(Unresolved::NoSecurityId)?;
        let contract = match kind {
            MatrixKind::IndexFno => Contract::IndexFuture {
                symbol: symbol.clone(),
                expiry,
            },
            MatrixKind::Stocks => Contract::StockFuture {
                symbol: symbol.clone(),
                expiry,
                exchange: snapshot.futures_exchange(symbol),
            },
        };
        Ok((
            Resolved {
                security_id,
                contract,
            },
            expiry,
        ))
    }

    pub(super) fn resolve<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        leg: &Leg,
        action: Action,
        second: u64,
    ) -> Result<Found, Unresolved> {
        let (contract, lot) = match leg.instrument {
            Instrument::Option { side } => {
                let snapshot = view.at(second).ok_or(Unresolved::NoPrice)?;
                let snapshot = snapshot.with_atm_spot(self.atm_spot);
                let rule = leg.strike.as_ref().ok_or(Unresolved::NoStrike)?;
                let selecting = Selecting {
                    price: self.rules.document.selection_price,
                    rates: self.rules.risk_free_rates,
                    sessions: self.rules.sessions,
                    wing: is_hedge(self.rules.document, &leg.id),
                };
                let position = strike_position(&snapshot, rule, side, &selecting)?;
                if rule.reads_delta() {
                    let used = rate_in_force(selecting.rates, self.rules.date);
                    self.risk_free_rate.set(used.map(|row| row.id));
                }
                let chain = chain_side(side);
                selection_price(
                    &snapshot,
                    chain,
                    position,
                    self.rules.document.selection_price,
                )
                .ok_or(Unresolved::NoPrice)?;
                let id = snapshot
                    .security_id(chain, position)
                    .ok_or(Unresolved::NoSecurityId)?;
                let option_type = match side {
                    OptionSide::Ce => OptionType::Ce,
                    OptionSide::Pe => OptionType::Pe,
                };
                let (strike_paise, expiry) = (snapshot.strikes()[position], snapshot.expiry_date());
                let option = match self.rules.document.underlying {
                    Underlying::Index { .. } => Resolved::option,
                    Underlying::Stock { .. } => Resolved::stock_option,
                };
                (
                    option(id, option_type, strike_paise, expiry),
                    self.rules.lot.ok_or(Unresolved::NoLotSize)?,
                )
            }
            Instrument::Future { slot } => {
                let (resolved, expiry) = self.future_at(view, slot, second)?;
                let (kind, symbol) = self.matrix_source();
                let charge_kind = if kind == MatrixKind::Stocks {
                    InstrumentKind::StockFuture
                } else {
                    InstrumentKind::IndexFuture
                };
                let lot = lot_size(self.rules.lot_sizes, symbol, charge_kind, expiry)
                    .ok_or(Unresolved::NoLotSize)?;
                (resolved, lot)
            }
            Instrument::Equity => {
                let Underlying::Stock { symbol } = &self.rules.document.underlying else {
                    return Err(Unresolved::NotListed);
                };
                let snapshot = view
                    .matrix_at(MatrixKind::Stocks, second)
                    .ok_or(Unresolved::NoPrice)?;
                let row = snapshot.row_of(symbol).ok_or(Unresolved::NotListed)?;
                let id = snapshot
                    .security_id(row, MatrixLeg::Spot)
                    .ok_or(Unresolved::NoSecurityId)?;
                let symbol = symbol.clone();
                let lot = lot_size(
                    self.rules.lot_sizes,
                    &symbol,
                    InstrumentKind::Equity,
                    self.rules.date,
                )
                .ok_or(Unresolved::NoLotSize)?;
                let contract = if self.rules.document.strategy_type == StrategyType::Intraday {
                    Contract::EquityIntraday { symbol }
                } else {
                    Contract::EquityDelivery { symbol }
                };
                (
                    Resolved {
                        security_id: id,
                        contract,
                    },
                    lot,
                )
            }
        };
        let quote = Quotes::held_at(view, &contract, second, side_of(action));
        let quote = quote.ok_or(Unresolved::NoPrice)?;
        let selected = match self.rules.document.selection_price {
            SelectionPrice::Ltp => quote.ltp,
            SelectionPrice::Mid => quote
                .bid
                .zip(quote.ask)
                .filter(|(bid, ask)| ask >= bid)
                .and_then(|(bid, ask)| bid.checked_add(ask).map(|sum| sum / 2)),
        };
        selected.ok_or(Unresolved::NoPrice)?;
        leg.lots
            .literal()
            .and_then(|lots| i32::try_from(lots).ok())
            .ok_or(Unresolved::TooManyLots)?;
        let watched_price = watched(&quote, leg.risk.check_on, action);
        let notes = matches!(self.rules.document.entry, Entry::OverallMomentum { .. });
        if (leg.momentum.is_some() || notes) && watched_price.is_none() {
            return Err(Unresolved::NoPrice);
        }
        Ok((contract, lot, watched_price))
    }
}
