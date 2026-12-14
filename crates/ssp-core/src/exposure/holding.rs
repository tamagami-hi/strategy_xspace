use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::chain::header::IST;
use crate::archive::layout::MatrixKind;
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::results::trades::{OptionType, Trade};
use crate::tables::InstrumentKind;
use time::{Date, OffsetDateTime};

const MS_PER_SECOND: i64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contract {
    Option {
        side: ChainSide,
        strike: i64,
        expiry: Date,
    },
    Quoted {
        kind: MatrixKind,
        symbol: String,
        expiry: Option<Date>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub second: u64,
    pub date: Date,
    pub price: i64,
    pub fill: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Holding {
    pub trade: u32,
    pub signed_quantity: f64,
    pub kind: UnderlyingKind,
    pub contract: Contract,
    pub entry_second: u64,
    pub entry_date: Date,
    pub entry_price: i64,
    pub entry_fill: u32,
    pub exit: Option<Exit>,
}

pub fn kind_of(underlying: &str) -> UnderlyingKind {
    match exchange_of(UnderlyingKind::Index, underlying) {
        Some(_) => UnderlyingKind::Index,
        None => UnderlyingKind::Stock,
    }
}

fn contract_of(trade: &Trade) -> Option<Contract> {
    if let Some(option_type) = trade.option_type {
        let side = match option_type {
            OptionType::Ce => ChainSide::Call,
            OptionType::Pe => ChainSide::Put,
        };
        return Some(Contract::Option {
            side,
            strike: trade.strike?,
            expiry: trade.expiry?,
        });
    }
    let kind = match kind_of(&trade.underlying) {
        UnderlyingKind::Index => MatrixKind::IndexFno,
        UnderlyingKind::Stock => MatrixKind::Stocks,
    };
    Some(Contract::Quoted {
        kind,
        symbol: trade.underlying.clone(),
        expiry: trade.expiry,
    })
}

pub fn second_of(ms: i64) -> Option<u64> {
    u64::try_from(ms / MS_PER_SECOND).ok()
}

pub fn date_of(second: u64) -> Option<Date> {
    let moment = OffsetDateTime::from_unix_timestamp(i64::try_from(second).ok()?).ok()?;
    Some(moment.to_offset(IST).date())
}

fn exit_of(trade: &Trade) -> Option<Exit> {
    let second = second_of(trade.exit_ts?)?;
    Some(Exit {
        second,
        date: date_of(second)?,
        price: trade.exit_price?,
        fill: trade.exit_fill_id,
    })
}

impl Holding {
    pub fn of(trade: &Trade) -> Option<Self> {
        Some(Self {
            trade: trade.trade_id,
            signed_quantity: (f64::from(trade.side.sign())) * trade.quantity as f64,
            kind: kind_of(&trade.underlying),
            contract: contract_of(trade)?,
            entry_second: second_of(trade.entry_ts)?,
            entry_date: trade.entry_date,
            entry_price: trade.entry_price,
            entry_fill: trade.entry_fill_id,
            exit: exit_of(trade),
        })
    }

    pub fn held_on(&self, date: Date) -> bool {
        self.entry_date <= date && self.exit.is_none_or(|exit| exit.date >= date)
    }

    pub fn carried_past(&self, date: Date) -> bool {
        self.entry_date <= date && self.exit.is_none_or(|exit| exit.date > date)
    }

    pub fn is_option(&self) -> bool {
        matches!(self.contract, Contract::Option { .. })
    }

    pub fn expiry(&self) -> Option<Date> {
        match &self.contract {
            Contract::Option { expiry, .. } => Some(*expiry),
            Contract::Quoted { expiry, .. } => *expiry,
        }
    }

    pub fn instrument(&self) -> InstrumentKind {
        match (&self.contract, self.kind) {
            (Contract::Option { .. }, UnderlyingKind::Index) => InstrumentKind::IndexOption,
            (Contract::Option { .. }, UnderlyingKind::Stock) => InstrumentKind::StockOption,
            (Contract::Quoted { expiry: None, .. }, _) => InstrumentKind::Equity,
            (Contract::Quoted { .. }, UnderlyingKind::Index) => InstrumentKind::IndexFuture,
            (Contract::Quoted { .. }, UnderlyingKind::Stock) => InstrumentKind::StockFuture,
        }
    }

    pub fn open_after(&self, fill: u32) -> bool {
        self.entry_fill <= fill
            && self
                .exit
                .is_none_or(|exit| exit.fill.is_none_or(|closing| closing > fill))
    }
}
