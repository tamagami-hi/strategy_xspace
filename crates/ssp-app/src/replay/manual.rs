use crate::replay::book::{Contract, Exit, Instrument, Leg, ManualBook, Order};
use crate::replay::book_trades::trades_of;
use crate::replay::book_view::{Exported, Filled, book_view, export_view, fill_view};
use crate::replay::margin::MarginBook;
use crate::replay::refusal::{NoPrice, Refusal};
use crate::replay::series::held_strike;
use serde_json::Value;
use ssp_core::archive::chain::columns::PriceField;
use ssp_core::archive::layout::Underlying;
use ssp_core::costs::lots::{Lot, lot_size};
use ssp_core::exchange::Exchange;
use ssp_core::registry::key::{Index, Key};
use ssp_core::registry::table::Registry;
use ssp_core::results::fills::Side;
use ssp_core::tables::{HolidayRow, InstrumentKind, LotSizeRow, SessionRow};
use ssp_core::view::{Holds, Snapshot, View};
use time::Date;

pub struct ManualRows {
    pub underlying: String,
    pub date: Date,
    pub exchange: Option<Exchange>,
    pub sessions: Vec<SessionRow>,
    pub holidays: Vec<HolidayRow>,
    pub lot_sizes: Vec<LotSizeRow>,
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
}

pub struct Manual<'r> {
    rows: ManualRows,
    registry: &'r Registry,
    book: ManualBook,
}

fn held(snapshot: &Snapshot<'_>, instrument: &Instrument) -> Result<(), Refusal> {
    let Contract::Option { strike_paise, .. } = instrument.contract else {
        return Err(Refusal::NoFuture);
    };
    let expires = snapshot.expiry_date();
    if expires != instrument.expiry {
        let asked = instrument.expiry;
        return Err(Refusal::OtherExpiry {
            asked,
            held: expires,
        });
    }
    let strike = held_strike(snapshot.columns(), Some(strike_paise));
    strike
        .map(|_| ())
        .map_err(|_| Refusal::NotInDay { strike_paise })
}

fn quoted(snapshot: &Snapshot<'_>, instrument: &Instrument, second: u64) -> Result<i64, Refusal> {
    let Contract::Option { side, strike_paise } = instrument.contract else {
        return Err(Refusal::NoFuture);
    };
    let no_price = |why| Refusal::NoPrice {
        instrument: *instrument,
        second,
        why,
    };
    if snapshot.expiry_date() != instrument.expiry {
        return Err(no_price(NoPrice::OffAxis));
    }
    let position = snapshot.position_of(strike_paise);
    let position = position.ok_or_else(|| no_price(NoPrice::OffAxis))?;
    let price = snapshot.price(side, PriceField::Ltp, position);
    price.ok_or_else(|| no_price(NoPrice::NoTrade))
}

pub fn price_at<D: Holds>(view: &View<'_, D>, instrument: &Instrument) -> Option<i64> {
    let snapshot = view.latest()?;
    quoted(&snapshot, instrument, snapshot.second()).ok()
}

fn chain_of<'v, D: Holds>(
    view: &'v View<'_, D>,
    instrument: &Instrument,
) -> Result<Snapshot<'v>, Refusal> {
    if instrument.contract == Contract::Future {
        return Err(Refusal::NoFuture);
    }
    view.latest().ok_or(Refusal::NoChain)
}

impl<'r> Manual<'r> {
    pub fn new(rows: ManualRows, registry: &'r Registry) -> Self {
        Self {
            rows,
            registry,
            book: ManualBook::default(),
        }
    }

    pub fn book(&self) -> &ManualBook {
        &self.book
    }

    fn lot_of(&self, instrument: &Instrument, lots: i64) -> Result<Lot, Refusal> {
        let rows = &self.rows;
        let kind = InstrumentKind::IndexOption;
        let found = lot_size(&rows.lot_sizes, &rows.underlying, kind, instrument.expiry);
        let lot = found.ok_or_else(|| Refusal::NoLotSize {
            underlying: rows.underlying.clone(),
            expiry: instrument.expiry,
        })?;
        let units = lots.checked_mul(i64::from(lot.size));
        units.map(|_| lot).ok_or(Refusal::TooMany { lots })
    }

    fn security_of(&self, instrument: &Instrument) -> Option<u32> {
        let Contract::Option { side, strike_paise } = instrument.contract else {
            return None;
        };
        let underlying = Underlying::from_name(&self.rows.underlying)?;
        let key = Key::IndexOption {
            index: Index::classified(underlying)?,
            expiry: instrument.expiry,
            strike_paise,
            side,
        };
        self.registry.id(&key)
    }

    pub fn serve<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        asked: BookAsked,
    ) -> Result<Value, Refusal> {
        match asked {
            BookAsked::Place(asked) => self.place(view, second, &asked),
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
        book_view(&self.book, second, |instrument| price_at(view, instrument))
    }

    fn place<D: Holds>(
        &mut self,
        view: &View<'_, D>,
        second: u64,
        asked: &Asked,
    ) -> Result<Value, Refusal> {
        let snapshot = chain_of(view, &asked.instrument)?;
        held(&snapshot, &asked.instrument)?;
        let lot = self.lot_of(&asked.instrument, asked.lots)?;
        let price = quoted(&snapshot, &asked.instrument, second)?;
        let order = Order {
            instrument: asked.instrument,
            security_id: self.security_of(&asked.instrument),
            side: asked.side,
            lots: asked.lots,
            lot,
        };
        let placed = self.book.place(&order, second, price);
        let placed = placed.map_err(|_| Refusal::BookFull)?;
        let filled = Filled {
            order: &order,
            placed: &placed,
            second,
            price_paise: price,
            price_ms: snapshot.timestamp_ms(),
        };
        Ok(fill_view(&filled, self.view(view, second)))
    }

    fn imported_leg<D: Holds>(&self, view: &View<'_, D>, leg: ImportedLeg) -> Result<Leg, Refusal> {
        let snapshot = chain_of(view, &leg.instrument)?;
        held(&snapshot, &leg.instrument)?;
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
            self.imported_leg(view, leg).map_err(refused)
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
