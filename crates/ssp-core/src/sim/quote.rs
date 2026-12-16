use super::together::{spot_side, together_spot};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side as ChainSide};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::candles::path::{Point, held_point};
use crate::exchange::Exchange;
use crate::instrument::{InstrumentKey, Kind, OptionSide};
use crate::results::fills::Side;
use crate::results::trades::OptionType;
use crate::tables::InstrumentKind;
use crate::view::matrix::MatrixSnapshot;
use crate::view::{Holds, Snapshot, View};
use time::Date;

pub const TOUCH_CROSSED: &str = "touch_crossed";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instrument {
    pub security_id: u32,
    pub key: InstrumentKey,
    pub contract: Contract,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Contract {
    IndexOption {
        option_type: OptionType,
        strike_paise: i64,
        expiry: Date,
    },
    IndexFuture {
        symbol: String,
        expiry: Date,
    },
    StockFuture {
        symbol: String,
        expiry: Date,
        exchange: Exchange,
    },
    StockOption {
        option_type: OptionType,
        strike_paise: i64,
        expiry: Date,
    },
    EquityIntraday {
        symbol: String,
    },
    EquityDelivery {
        symbol: String,
    },
}

impl Instrument {
    pub fn new(security_id: u32, key: InstrumentKey, intraday: bool) -> Option<Self> {
        let symbol = key.name().to_string();
        let option_type = match key.side() {
            OptionSide::Ce => Some(OptionType::Ce),
            OptionSide::Pe => Some(OptionType::Pe),
            OptionSide::None => None,
        };
        let strike_paise = i64::from(key.strike_paise());
        let contract = match key.kind() {
            Kind::Idx => return None,
            Kind::Opt => Contract::IndexOption {
                option_type: option_type?,
                strike_paise,
                expiry: key.expiry()?,
            },
            Kind::Sopt => Contract::StockOption {
                option_type: option_type?,
                strike_paise,
                expiry: key.expiry()?,
            },
            Kind::Fut => Contract::IndexFuture {
                symbol,
                expiry: key.expiry()?,
            },
            Kind::Sfut => Contract::StockFuture {
                symbol,
                expiry: key.expiry()?,
                exchange: key.venue(),
            },
            Kind::Eq if intraday => Contract::EquityIntraday { symbol },
            Kind::Eq => Contract::EquityDelivery { symbol },
        };
        Some(Self {
            security_id,
            key,
            contract,
        })
    }

    pub fn expiry(&self) -> Option<Date> {
        match self.contract {
            Contract::IndexOption { expiry, .. }
            | Contract::IndexFuture { expiry, .. }
            | Contract::StockFuture { expiry, .. }
            | Contract::StockOption { expiry, .. } => Some(expiry),
            Contract::EquityIntraday { .. } | Contract::EquityDelivery { .. } => None,
        }
    }

    pub fn option_details(&self) -> Option<(OptionType, i64, Date)> {
        match self.contract {
            Contract::IndexOption {
                option_type,
                strike_paise,
                expiry,
            }
            | Contract::StockOption {
                option_type,
                strike_paise,
                expiry,
            } => Some((option_type, strike_paise, expiry)),
            Contract::IndexFuture { .. }
            | Contract::StockFuture { .. }
            | Contract::EquityIntraday { .. }
            | Contract::EquityDelivery { .. } => None,
        }
    }

    pub fn intraday(self) -> Self {
        let contract = match self.contract {
            Contract::EquityDelivery { symbol } => Contract::EquityIntraday { symbol },
            contract => contract,
        };
        Self { contract, ..self }
    }

    pub fn charged_on(&self, run: Exchange) -> Exchange {
        match self.contract {
            Contract::StockFuture { exchange, .. } => exchange,
            _ => run,
        }
    }

    pub fn kind(&self) -> InstrumentKind {
        match self.contract {
            Contract::IndexOption { .. } => InstrumentKind::IndexOption,
            Contract::IndexFuture { .. } => InstrumentKind::IndexFuture,
            Contract::StockFuture { .. } => InstrumentKind::StockFuture,
            Contract::StockOption { .. } => InstrumentKind::StockOption,
            Contract::EquityIntraday { .. } => InstrumentKind::EquityIntraday,
            Contract::EquityDelivery { .. } => InstrumentKind::EquityDelivery,
        }
    }

    pub(super) fn source(&self) -> Option<(MatrixKind, &str)> {
        match &self.contract {
            Contract::IndexOption { .. } | Contract::StockOption { .. } => None,
            Contract::IndexFuture { symbol, .. } => Some((MatrixKind::IndexFno, symbol)),
            Contract::StockFuture { symbol, .. }
            | Contract::EquityIntraday { symbol }
            | Contract::EquityDelivery { symbol } => Some((MatrixKind::Stocks, symbol)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub second: u64,
    pub ltp: Option<i64>,
    pub bid: Option<i64>,
    pub ask: Option<i64>,
    pub bid_qty: u64,
    pub ask_qty: u64,
    pub oi: Option<u64>,
    pub volume: Option<u64>,
}

impl Quote {
    pub fn crossed(&self) -> bool {
        matches!((self.bid, self.ask), (Some(bid), Some(ask)) if ask < bid)
    }

    pub fn touch(&self, side: Side) -> Option<(i64, u64)> {
        if self.crossed() {
            return None;
        }
        match side {
            Side::Buy => self.ask.map(|ask| (ask, self.ask_qty)),
            Side::Sell => self.bid.map(|bid| (bid, self.bid_qty)),
        }
    }

    pub fn lacks_oi(&self) -> bool {
        self.oi == Some(0)
    }

    pub fn untraded(&self) -> bool {
        self.volume == Some(0)
    }

    pub fn traded_ltp(&self) -> Option<i64> {
        self.volume.filter(|volume| *volume > 0).and(self.ltp)
    }
}

pub trait Quotes {
    fn at(&self, instrument: &Instrument, second: u64) -> Option<Quote>;
    fn latest(&self, instrument: &Instrument) -> Option<Quote>;
    fn spot(&self, second: u64) -> Option<i64>;

    fn held_at(&self, instrument: &Instrument, second: u64, _held: Side) -> Option<Quote> {
        self.at(instrument, second)
    }

    fn held_latest(&self, instrument: &Instrument, _held: Side) -> Option<Quote> {
        self.latest(instrument)
    }

    fn walked_spot(&self, _second: u64) -> Option<Point> {
        None
    }
}

fn chain_side(option_type: OptionType) -> ChainSide {
    match option_type {
        OptionType::Ce => ChainSide::Call,
        OptionType::Pe => ChainSide::Put,
    }
}

pub fn quote_of(snapshot: &Snapshot<'_>, instrument: &Instrument) -> Option<Quote> {
    quote_read(snapshot, instrument, PriceField::Ltp)
}

fn quote_read(snapshot: &Snapshot<'_>, instrument: &Instrument, last: PriceField) -> Option<Quote> {
    let (option_type, strike_paise, expiry) = instrument.option_details()?;
    let position = snapshot.position_of(strike_paise)?;
    let side = chain_side(option_type);
    if snapshot.expiry_date() != expiry || snapshot.key(side, position) != Ok(instrument.key) {
        return None;
    }
    let price = |field| held_price(snapshot, side, field, position);
    let quantity = |field| snapshot.held_quantity(side, field, position);
    Some(Quote {
        second: snapshot.second(),
        ltp: price(last),
        bid: price(PriceField::Bid),
        ask: price(PriceField::Ask),
        bid_qty: quantity(QuantityField::BidQty).unwrap_or(0),
        ask_qty: quantity(QuantityField::AskQty).unwrap_or(0),
        oi: quantity(QuantityField::Oi),
        volume: quantity(QuantityField::Volume),
    })
}

fn held_price(
    snapshot: &Snapshot<'_>,
    side: ChainSide,
    field: PriceField,
    position: usize,
) -> Option<i64> {
    let held = snapshot.columns().holds(Column::Price(field));
    held.then(|| snapshot.price(side, field, position))
        .flatten()
}

pub fn walked_side<D: Holds>(view: &View<D>, held: Side, entered: u64, second: u64) -> Side {
    let walked = view.walked().filter(|walked| walked.path.is_adverse());
    let rest_of_entry_bar = walked.is_some_and(|walked| {
        let grid = walked.grid;
        grid.point_of(entered) == Some(1)
            && grid.point_of(second) == Some(2)
            && grid.start_of(entered) == grid.start_of(second)
    });
    match rest_of_entry_bar {
        true => held.opposite(),
        false => held,
    }
}

fn held_field<D: Holds>(
    view: &View<D>,
    second: u64,
    held: Option<Side>,
    side: ChainSide,
) -> PriceField {
    let Some(held) = held else {
        return PriceField::Ltp;
    };
    if let Some(spot) = together_spot(view, second) {
        return spot.for_side(side).held_field();
    }
    let adverse = view.walked().filter(|walked| walked.path.is_adverse());
    let point = adverse.and_then(|walked| walked.grid.point_of(second));
    let read = point.and_then(|point| held_point(point, held));
    read.map_or(PriceField::Ltp, Point::held_field)
}

pub fn spot_read<D: Holds>(
    view: &View<D>,
    instrument: &Instrument,
    second: u64,
    spot: Point,
) -> Option<Quote> {
    let field = spot.for_side(spot_side(instrument)).held_field();
    read_with(view, instrument, second, |_| field)
}

fn read_at<D: Holds>(
    view: &View<D>,
    instrument: &Instrument,
    second: u64,
    held: Option<Side>,
) -> Option<Quote> {
    let side = spot_side(instrument);
    read_with(view, instrument, second, |at| {
        held_field(view, at, held, side)
    })
}

fn read_with<D: Holds>(
    view: &View<D>,
    instrument: &Instrument,
    second: u64,
    field: impl Fn(u64) -> PriceField,
) -> Option<Quote> {
    if let Some((kind, symbol)) = instrument.source() {
        let snapshot = view.matrix_at(kind, second)?;
        let last = field(snapshot.second());
        return matrix_quote(&snapshot, instrument, symbol, last);
    }
    let snapshot = View::at(view, second)?;
    quote_read(&snapshot, instrument, field(snapshot.second()))
}

impl<D: Holds> Quotes for View<D> {
    fn at(&self, instrument: &Instrument, second: u64) -> Option<Quote> {
        read_at(self, instrument, second, None)
    }

    fn held_at(&self, instrument: &Instrument, second: u64, held: Side) -> Option<Quote> {
        read_at(self, instrument, second, Some(held))
    }

    fn held_latest(&self, instrument: &Instrument, held: Side) -> Option<Quote> {
        let second = Quotes::latest(self, instrument)?.second;
        read_at(self, instrument, second, Some(held))
    }

    fn latest(&self, instrument: &Instrument) -> Option<Quote> {
        if let Some((kind, symbol)) = instrument.source() {
            let last = PriceField::Ltp;
            return matrix_quote(&self.matrix_latest(kind)?, instrument, symbol, last);
        }
        quote_of(&View::latest(self)?, instrument)
    }

    fn spot(&self, second: u64) -> Option<i64> {
        View::at(self, second)?.spot()
    }

    fn walked_spot(&self, second: u64) -> Option<Point> {
        together_spot(self, second)
    }
}

fn matrix_quote(
    snapshot: &MatrixSnapshot<'_>,
    instrument: &Instrument,
    symbol: &str,
    last: PriceField,
) -> Option<Quote> {
    let row = snapshot.row_of(symbol)?;
    let leg = match instrument.expiry() {
        Some(expiry) => snapshot.leg_of(row, expiry)?,
        None => Leg::Spot,
    };
    if snapshot.expiry(row, leg) != instrument.expiry()
        || snapshot.key(row, leg) != Some(Ok(instrument.key))
    {
        return None;
    }
    Some(Quote {
        second: snapshot.second(),
        ltp: snapshot.price(row, leg, last),
        bid: snapshot.price(row, leg, PriceField::Bid),
        ask: snapshot.price(row, leg, PriceField::Ask),
        bid_qty: snapshot.quantity(row, leg, QuantityField::BidQty)?,
        ask_qty: snapshot.quantity(row, leg, QuantityField::AskQty)?,
        oi: None,
        volume: snapshot.held_quantity(row, leg, QuantityField::Volume),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/quote.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/quote_matrix.rs"]
mod matrix_tests;
