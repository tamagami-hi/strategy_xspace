use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Exit, Instrument, ManualBook, Order};
use crate::replay::book_charges::Charging;
use crate::replay::book_view::{Exported, Filled, book_view, export_view, fill_view};
use crate::replay::futures::{FutureTape, Futures, Quote};
use crate::replay::payoff::HeldLeg;
use crate::replay::refusal::{NoPrice, Refusal};
use crate::replay::refused::{RefusedOrder, RefusedOrders};
use crate::replay::series::held_strike;
use serde_json::Value;
use ssp_core::archive::chain::columns::{PriceField, Side as ChainSide};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::costs::lots::{Lot, lot_size};
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::registry::key::{Index, Key};
use ssp_core::registry::table::Registry;
use ssp_core::results::fills::Side;
use ssp_core::tables::{
    ChargeRow, HolidayRow, InstrumentKind, LotSizeRow, RiskFreeRateRow, SessionRow,
};
use ssp_core::view::{Holds, Snapshot, View};
use time::Date;

mod charges;
mod import;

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
}

pub struct Asked {
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
    pub second: Option<u64>,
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
    pub legs: Vec<ImportedLeg>,
}

pub enum BookAsked {
    Place(Asked),
    Read,
    Export,
    Import(Imported),
    Charges(Option<Charging>),
}

impl BookAsked {
    pub fn changes(&self) -> bool {
        matches!(self, Self::Place(_) | Self::Import(_) | Self::Charges(_))
    }

    pub fn places(&self) -> bool {
        matches!(self, Self::Place(_))
    }
}

pub struct Manual<'r> {
    rows: ManualRows,
    registry: &'r Registry,
    book: ManualBook,
    refused: RefusedOrders,
    charging: Option<Charging>,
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
    view: &View<'_, D>,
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

impl<'r> Manual<'r> {
    pub fn registry(&self) -> &'r Registry {
        self.registry
    }

    pub fn new(rows: ManualRows, registry: &'r Registry) -> Self {
        Self {
            rows,
            registry,
            book: ManualBook::default(),
            refused: RefusedOrders::default(),
            charging: None,
        }
    }

    pub fn book(&self) -> &ManualBook {
        &self.book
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

    pub fn held_legs(&self, second: u64) -> Vec<HeldLeg> {
        let legs = self.book.legs().iter().map(|leg| HeldLeg {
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

    fn lot_of(&self, instrument: &Instrument, lots: i64) -> Result<Lot, Refusal> {
        let rows = &self.rows;
        let kind = self.kind_of(instrument)?;
        let found = lot_size(&rows.lot_sizes, &rows.underlying, kind, instrument.expiry);
        let lot = found.ok_or_else(|| Refusal::NoLotSize {
            underlying: rows.underlying.clone(),
            kind,
            expiry: instrument.expiry,
        })?;
        let units = lots.checked_mul(i64::from(lot.size));
        units.map(|_| lot).ok_or(Refusal::TooMany { lots })
    }

    fn index(&self) -> Option<Index> {
        Index::classified(Underlying::from_name(&self.rows.underlying)?)
    }

    fn security_of(&self, instrument: &Instrument) -> Option<u32> {
        let expiry = instrument.expiry;
        let key = match instrument.contract {
            Contract::Option { side, strike_paise } => Key::IndexOption {
                index: self.index()?,
                expiry,
                strike_paise,
                side,
            },
            Contract::Future => match self.tape().ok()? {
                tape if tape.kind() == MatrixKind::Stocks => {
                    tape.stock_future(self.rows.underlying.clone(), expiry)
                }
                _ => Key::IndexFuture {
                    index: self.index()?,
                    expiry,
                },
            },
        };
        self.registry.id(&key)
    }

    fn tape(&self) -> Result<&FutureTape, Refusal> {
        match &self.rows.futures {
            Futures::Held(tape) => Ok(tape),
            Futures::Missing(why) => Err(Refusal::NoFuture { why: why.clone() }),
        }
    }

    fn in_day<D: Holds>(
        &self,
        view: &View<'_, D>,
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
        view: &View<'_, D>,
        second: u64,
        instrument: &Instrument,
    ) -> Result<Quote, Refusal> {
        match instrument.contract {
            Contract::Future => self.tape()?.quote(instrument, second),
            Contract::Option { side, strike_paise } => {
                let strike = Strike { side, strike_paise };
                option_quote(view, instrument, &strike, second)
            }
        }
    }

    pub fn price<D: Holds>(
        &self,
        view: &View<'_, D>,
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
        view: &View<'_, D>,
        second: u64,
        asked: BookAsked,
    ) -> Result<Value, Refusal> {
        match asked {
            BookAsked::Place(asked) => {
                let at = asked.second.unwrap_or(second);
                let placed = match at > second {
                    true => Err(Refusal::AheadOfReplay {
                        asked: at,
                        reached: second,
                    }),
                    false => self.place(view, at, &asked),
                };
                if let Err(refusal) = &placed {
                    self.refused.keep(RefusedOrder {
                        second: at,
                        instrument: asked.instrument,
                        side: asked.side,
                        lots: asked.lots,
                        refusal: refusal.clone(),
                    });
                }
                placed
            }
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
        }
    }

    pub fn view<D: Holds>(&self, view: &View<'_, D>, second: u64) -> Value {
        let mut book = book_view(&self.book_at(second), second, |instrument| {
            self.price(view, second, instrument)
        });
        book["refused"] = self.refused.view();
        book["charges"] = self.charges_view(second, book["total_paise"].as_i64());
        book
    }

    fn place<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        asked: &Asked,
    ) -> Result<Value, Refusal> {
        self.in_day(view, second, &asked.instrument)?;
        let lot = self.lot_of(&asked.instrument, asked.lots)?;
        let quote = self.quote(view, second, &asked.instrument)?;
        let order = Order {
            instrument: asked.instrument,
            security_id: self.security_of(&asked.instrument),
            side: asked.side,
            lots: asked.lots,
            lot,
        };
        let placed = self.book.place(&order, second, quote.price_paise);
        let placed = placed.map_err(|_| Refusal::BookFull)?;
        let filled = Filled {
            order: &order,
            placed: &placed,
            second,
            price_paise: quote.price_paise,
            price_ms: quote.price_ms,
        };
        Ok(fill_view(&filled, self.view(view, second)))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/manual.rs"]
mod tests;
