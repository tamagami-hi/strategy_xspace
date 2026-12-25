use crate::replay::alert_market::OptionPricing;
use crate::replay::alerts::Quotes;
use crate::replay::book::{Contract, Exit, Instrument, ManualBook};
use crate::replay::book_charges::Charging;
use crate::replay::book_view::{Exported, book_view, export_view};
use crate::replay::day::Priced;
use crate::replay::futures::{FutureTape, Futures, Quote};
use crate::replay::keyed::KeyedOrders;
use crate::replay::payoff::HeldLeg;
use crate::replay::refusal::{NoPrice, Refusal};
use crate::replay::refused::RefusedOrders;
use crate::replay::rules::Rules;
use crate::replay::series::held_strike;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{PriceField, Side as ChainSide};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::MatrixKind;
use ssp_core::backtest::stood_in::gap_of;
use ssp_core::costs::lots::{Lot, lot_size};
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::instrument::of_day::{future_key, option_key};
use ssp_core::instrument::{InstrumentKey, KeyError};
use ssp_core::results::fills::Side;
use ssp_core::stand_ins::NoLot;
use ssp_core::tables::{
    ChargeRow, HolidayRow, InstrumentKind, LotSizeRow, RiskFreeRateRow, SessionRow,
};
use ssp_core::view::{Holds, Snapshot, View};
use std::sync::Arc;
use time::Date;
use uuid::Uuid;

mod charges;
mod import;
mod market;
mod order;
mod rules;

pub struct ManualRows {
    pub underlying: String,
    pub kind: UnderlyingKind,
    pub date: Date,
    pub exchange: Option<Exchange>,
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub rates: Vec<RiskFreeRateRow>,
    pub charges: Vec<ChargeRow>,
    pub futures: Futures,
    pub pricing: OptionPricing,
    pub priced: Priced,
    pub stand_ins: Vec<String>,
    pub no_lot: Vec<NoLot>,
}

pub struct Asked {
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
    pub second: Option<u64>,
    pub key: Option<Uuid>,
}

pub struct ImportedLeg {
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
    pub entry_paise: i64,
    pub entry_second: u64,
    pub exits: Vec<Exit>,
}

pub struct Imported {
    pub underlying: String,
    pub date: Date,
    pub legs: Vec<ImportedLeg>,
}

pub enum BookAsked {
    Place(Asked),
    Read,
    Export,
    Import(Imported),
    Charges(Option<Charging>),
    Undo(u16),
    Rules {
        leg: u16,
        rules: Option<Value>,
        quotes: Quotes,
    },
}

impl BookAsked {
    pub fn changes(&self) -> bool {
        matches!(
            self,
            Self::Place(_)
                | Self::Import(_)
                | Self::Charges(_)
                | Self::Undo(_)
                | Self::Rules { .. }
        )
    }

    pub fn places(&self) -> bool {
        matches!(self, Self::Place(_))
    }
}

pub type Viewed<'a, D> = (&'a View<D>, Option<&'a View<Arc<DayColumns>>>);

pub struct Manual {
    rows: ManualRows,
    book: ManualBook,
    refused: RefusedOrders,
    keyed: KeyedOrders,
    charging: Option<Charging>,
    rules: Rules,
}

pub(in crate::replay) fn quote_with<D: Holds>(
    rows: &ManualRows,
    view: &View<D>,
    second: u64,
    instrument: &Instrument,
) -> Result<Quote, Refusal> {
    match instrument.contract {
        Contract::Future => tape_of(rows)?.quote(instrument, second),
        Contract::Option { side, strike_paise } => {
            let strike = Strike { side, strike_paise };
            option_quote(view, instrument, &strike, second)
        }
    }
}

fn tape_of(rows: &ManualRows) -> Result<&FutureTape, Refusal> {
    match &rows.futures {
        Futures::Held(tape) => Ok(tape),
        Futures::Missing(why) => Err(Refusal::NoFuture { why: why.clone() }),
    }
}

fn held(snapshot: &Snapshot<'_>, expiry: Date, strike_paise: i64) -> Result<(), Refusal> {
    let expires = snapshot.expiry_date();
    if expires != expiry {
        return Err(Refusal::OtherExpiry {
            asked: expiry,
            held: expires,
        });
    }
    let strike = held_strike(snapshot.columns(), Some(strike_paise));
    strike
        .map(|_| ())
        .map_err(|_| Refusal::NotInDay { strike_paise })
}

struct Strike {
    side: ChainSide,
    strike_paise: i64,
}

fn quoted(
    day: &DayColumns,
    frame: usize,
    instrument: &Instrument,
    strike: &Strike,
    second: u64,
) -> Result<i64, Refusal> {
    let no_price = |why| Refusal::NoPrice {
        instrument: *instrument,
        second,
        why,
    };
    if day.expiry_date() != instrument.expiry {
        return Err(no_price(NoPrice::OffAxis));
    }
    let position = day.strikes(frame).binary_search(&strike.strike_paise);
    let position = position.map_err(|_| no_price(NoPrice::OffAxis))?;
    let price = day.price(frame, strike.side, PriceField::Ltp, position);
    price.ok_or_else(|| no_price(NoPrice::NoTrade))
}

fn option_quote<D: Holds>(
    view: &View<D>,
    instrument: &Instrument,
    strike: &Strike,
    second: u64,
) -> Result<Quote, Refusal> {
    let snapshot = view.latest().ok_or(Refusal::NoChain)?;
    let day = snapshot.columns();
    let frame = day.at_or_before(second).ok_or(Refusal::NoPrice {
        instrument: *instrument,
        second,
        why: NoPrice::NoChainFrame,
    })?;
    let price_paise = quoted(day, frame, instrument, strike, second)?;
    Ok(Quote {
        price_paise,
        price_ms: day.timestamp_ms(frame),
    })
}

impl Manual {
    pub fn new(rows: ManualRows) -> Self {
        Self {
            rows,
            book: ManualBook::default(),
            refused: RefusedOrders::default(),
            keyed: KeyedOrders::default(),
            charging: None,
            rules: Rules::default(),
        }
    }

    pub fn book_at(&self, second: u64) -> ManualBook {
        self.book.as_of(second)
    }

    pub fn rows(&self) -> &ManualRows {
        &self.rows
    }

    pub fn future_price(&self, instrument: &Instrument, second: u64) -> Result<i64, Refusal> {
        let quote = self.tape()?.quote(instrument, second)?;
        Ok(quote.price_paise)
    }

    pub fn held_legs(&self, reached: u64, second: u64) -> Vec<HeldLeg> {
        let book = self.book_at(reached);
        let legs = book.legs().iter().map(|leg| HeldLeg {
            future: matches!(leg.instrument.contract, Contract::Future)
                .then(|| self.future_price(&leg.instrument, second)),
            leg: leg.clone(),
        });
        legs.collect()
    }

    fn kind_of(&self, instrument: &Instrument) -> Result<InstrumentKind, Refusal> {
        Ok(match instrument.contract {
            Contract::Option { .. } => InstrumentKind::option_on(self.rows.kind),
            Contract::Future => match self.tape()?.kind() {
                MatrixKind::IndexFno => InstrumentKind::IndexFuture,
                MatrixKind::Stocks => InstrumentKind::StockFuture,
            },
        })
    }

    fn no_lot_for(&self, kind: InstrumentKind, expiry: Date) -> Option<String> {
        let (gap, _) = gap_of(&self.rows.no_lot, &[(kind, expiry)])?;
        Some(gap.why())
    }

    fn lot_of(&self, instrument: &Instrument, lots: i64) -> Result<Lot, Refusal> {
        let rows = &self.rows;
        let kind = self.kind_of(instrument)?;
        let found = lot_size(&rows.lot_sizes, &rows.underlying, kind, instrument.expiry);
        let lot = found.ok_or_else(|| Refusal::NoLotSize {
            underlying: rows.underlying.clone(),
            kind,
            expiry: instrument.expiry,
            why: self.no_lot_for(kind, instrument.expiry),
        })?;
        let units = lots.checked_mul(i64::from(lot.size));
        units.map(|_| lot).ok_or(Refusal::TooMany { lots })
    }

    pub fn key_of(&self, instrument: &Instrument) -> Result<InstrumentKey, KeyError> {
        let (underlying, expiry) = (self.rows.underlying.as_str(), instrument.expiry);
        match (instrument.contract, &self.rows.futures) {
            (Contract::Option { side, strike_paise }, _) => {
                option_key(underlying, expiry, strike_paise, side)
            }
            (Contract::Future, Futures::Held(tape)) => tape.future_key(underlying, expiry),
            (Contract::Future, Futures::Missing(_)) => {
                let kind = match self.rows.kind {
                    UnderlyingKind::Index => MatrixKind::IndexFno,
                    UnderlyingKind::Stock => MatrixKind::Stocks,
                };
                future_key(underlying, expiry, kind, None)
            }
        }
    }

    fn tape(&self) -> Result<&FutureTape, Refusal> {
        tape_of(&self.rows)
    }

    fn in_day<D: Holds>(
        &self,
        view: &View<D>,
        second: u64,
        instrument: &Instrument,
    ) -> Result<(), Refusal> {
        match instrument.contract {
            Contract::Future => self.tape()?.held(instrument.expiry, second),
            Contract::Option { strike_paise, .. } => {
                let snapshot = view.latest().ok_or(Refusal::NoChain)?;
                held(&snapshot, instrument.expiry, strike_paise)
            }
        }
    }

    fn quote<D: Holds>(
        &self,
        view: &View<D>,
        second: u64,
        instrument: &Instrument,
    ) -> Result<Quote, Refusal> {
        quote_with(&self.rows, view, second, instrument)
    }

    pub fn price<D: Holds>(
        &self,
        view: &View<D>,
        second: u64,
        instrument: &Instrument,
    ) -> Option<i64> {
        match instrument.contract {
            Contract::Future => {
                let quote = self.tape().ok()?.quote(instrument, second).ok()?;
                Some(quote.price_paise)
            }
            Contract::Option { side, strike_paise } => {
                let strike = Strike { side, strike_paise };
                let snapshot = view.latest()?;
                let (day, frame) = (snapshot.columns(), snapshot.frame());
                quoted(day, frame, instrument, &strike, snapshot.second()).ok()
            }
        }
    }

    pub fn serve<D: Holds>(
        &mut self,
        (view, quotes): Viewed<'_, D>,
        frames: &[u64],
        second: u64,
        asked: BookAsked,
    ) -> Result<Value, Refusal> {
        match asked.changes() {
            true => self.rebuild_rules((view, quotes), frames, second),
            false => self.advance_rules((view, quotes), frames, second),
        }
        self.served(view, second, asked)
    }

    fn served<D: Holds>(
        &mut self,
        view: &View<D>,
        second: u64,
        asked: BookAsked,
    ) -> Result<Value, Refusal> {
        match asked {
            BookAsked::Place(asked) => self.order(view, second, &asked),
            BookAsked::Read => Ok(self.view(view, second)),
            BookAsked::Export => {
                let rows = &self.rows;
                let exported = Exported {
                    underlying: &rows.underlying,
                    date: rows.date,
                    second,
                };
                Ok(export_view(&self.book, &exported))
            }
            BookAsked::Import(imported) => self.import(view, second, imported),
            BookAsked::Charges(charging) => {
                self.charging = charging;
                Ok(self.view(view, second))
            }
            BookAsked::Undo(leg) => self.undo(view, second, leg),
            BookAsked::Rules { leg, rules, .. } => self.set_rules(view, second, leg, rules),
        }
    }

    pub fn view<D: Holds>(&self, view: &View<D>, second: u64) -> Value {
        let mut book = book_view(&self.book_at(second), second, |instrument| {
            self.price(view, second, instrument)
        });
        book["refused"] = self.refused.view(&self.rows.underlying);
        book["charges"] = self.charges_view(second, book["total_paise"].as_i64());
        if !self.rows.stand_ins.is_empty() {
            book["stand_ins"] = json!(self.rows.stand_ins);
        }
        self.rules_on(&mut book, view, second);
        book
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/manual.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/stock_rules.rs"]
mod stock_rule_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/leg_unpriced.rs"]
mod leg_unpriced_tests;
