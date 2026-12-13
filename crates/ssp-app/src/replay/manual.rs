use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Exit, Instrument, Leg, ManualBook, Order};
use crate::replay::book_trades::trades_of;
use crate::replay::book_view::{Exported, Filled, book_view, export_view, fill_view};
use crate::replay::futures::{FutureTape, Futures, Quote};
use crate::replay::margin::MarginBook;
use crate::replay::payoff::HeldLeg;
use crate::replay::refusal::{NoPrice, Refusal};
use crate::replay::refused::{RefusedOrder, RefusedOrders};
use crate::replay::series::held_strike;
use serde_json::Value;
use ssp_core::archive::chain::columns::{PriceField, Side as ChainSide};
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::costs::lots::{Lot, lot_size};
use ssp_core::exchange::Exchange;
use ssp_core::registry::key::{Index, Key};
use ssp_core::registry::table::Registry;
use ssp_core::results::fills::Side;
use ssp_core::tables::{HolidayRow, InstrumentKind, LotSizeRow, RiskFreeRateRow, SessionRow};
use ssp_core::view::{Holds, Snapshot, View};
use time::Date;

pub struct ManualRows {
    pub underlying: String,
    pub date: Date,
    pub exchange: Option<Exchange>,
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
    pub lot_sizes: Vec<LotSizeRow>,
    pub rates: Vec<RiskFreeRateRow>,
    pub futures: Futures,
    pub pricing: OptionPricing,
}

pub struct Asked {
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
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
}

impl BookAsked {
    pub fn changes(&self) -> bool {
        matches!(self, Self::Place(_) | Self::Import(_))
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
    snapshot: &Snapshot<'_>,
    instrument: &Instrument,
    strike: &Strike,
    second: u64,
) -> Result<i64, Refusal> {
    let no_price = |why| Refusal::NoPrice {
        instrument: *instrument,
        second,
        why,
    };
    if snapshot.expiry_date() != instrument.expiry {
        return Err(no_price(NoPrice::OffAxis));
    }
    let position = snapshot.position_of(strike.strike_paise);
    let position = position.ok_or_else(|| no_price(NoPrice::OffAxis))?;
    let price = snapshot.price(strike.side, PriceField::Ltp, position);
    price.ok_or_else(|| no_price(NoPrice::NoTrade))
}

fn option_quote<D: Holds>(
    view: &View<'_, D>,
    instrument: &Instrument,
    strike: &Strike,
    second: u64,
) -> Result<Quote, Refusal> {
    let snapshot = view.latest().ok_or(Refusal::NoChain)?;
    let price_paise = quoted(&snapshot, instrument, strike, second)?;
    Ok(Quote {
        price_paise,
        price_ms: snapshot.timestamp_ms(),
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
        }
    }

    pub fn book(&self) -> &ManualBook {
        &self.book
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

    fn lot_of(&self, instrument: &Instrument, lots: i64) -> Result<Lot, Refusal> {
        let rows = &self.rows;
        let kind = match instrument.contract {
            Contract::Option { .. } => InstrumentKind::IndexOption,
            Contract::Future => match self.tape()?.kind() {
                MatrixKind::IndexFno => InstrumentKind::IndexFuture,
                MatrixKind::Stocks => InstrumentKind::StockFuture,
            },
        };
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
            Contract::Future => match self.tape().ok()?.kind() {
                MatrixKind::IndexFno => Key::IndexFuture {
                    index: self.index()?,
                    expiry,
                },
                MatrixKind::Stocks => Key::StockFuture {
                    symbol: self.rows.underlying.clone(),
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
                quoted(&snapshot, instrument, &strike, snapshot.second()).ok()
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
                let placed = self.place(view, second, &asked);
                if let Err(refusal) = &placed {
                    self.refused.keep(RefusedOrder {
                        second,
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
        }
    }

    pub fn view<D: Holds>(&self, view: &View<'_, D>, second: u64) -> Value {
        let mut book = book_view(&self.book, second, |instrument| {
            self.price(view, second, instrument)
        });
        book["refused"] = self.refused.view();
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

    fn imported_leg<D: Holds>(
        &self,
        view: &View<'_, D>,
        second: u64,
        leg: ImportedLeg,
    ) -> Result<Leg, Refusal> {
        self.in_day(view, second, &leg.instrument)?;
        let lot = self.lot_of(&leg.instrument, leg.lots)?;
        Ok(Leg {
            id: 0,
            instrument: leg.instrument,
            security_id: self.security_of(&leg.instrument),
            side: leg.side,
            lots: leg.lots,
            lot,
            entry_paise: leg.entry_paise,
            entry_second: leg.entry_second,
            exits: leg.exits,
        })
    }

    fn import<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        imported: Imported,
    ) -> Result<Value, Refusal> {
        if imported.underlying != self.rows.underlying {
            return Err(Refusal::AnotherUnderlying {
                book: imported.underlying,
                replay: self.rows.underlying.clone(),
            });
        }
        let legs = imported.legs.into_iter().enumerate().map(|(at, leg)| {
            let refused = |refusal| Refusal::InLeg {
                leg: at,
                refusal: Box::new(refusal),
            };
            self.imported_leg(view, second, leg).map_err(refused)
        });
        let legs = legs.collect::<Result<Vec<Leg>, Refusal>>()?;
        self.book = ManualBook::replaced(legs).map_err(|_| Refusal::BookFull)?;
        Ok(self.view(view, second))
    }

    pub fn margin_book(&self, second: u64) -> Result<MarginBook, String> {
        let rows = &self.rows;
        let exchange = rows
            .exchange
            .ok_or_else(|| format!("{} has no exchange classified", rows.underlying))?;
        Ok(MarginBook {
            second,
            date: rows.date,
            exchange,
            trades: trades_of(&self.book, &rows.underlying, rows.date),
            sessions: rows.sessions.clone(),
            holidays: rows.holidays.clone(),
        })
    }
}
