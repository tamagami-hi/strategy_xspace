use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::chain::header::IST;
use crate::archive::layout::MatrixKind;
use crate::exchange::UnderlyingKind;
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
    pub until: Option<Date>,
}

fn contract_of(trade: &Trade, run: UnderlyingKind) -> Option<Contract> {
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
    let kind = match run {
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

impl Contract {
    fn expiry(&self) -> Option<Date> {
        match self {
            Self::Option { expiry, .. } => Some(*expiry),
            Self::Quoted { expiry, .. } => *expiry,
        }
    }
}

impl Holding {
    pub fn of(trade: &Trade, run: UnderlyingKind) -> Option<Self> {
        let contract = contract_of(trade, run)?;
        let exit = exit_of(trade);
        Some(Self {
            trade: trade.trade_id,
            signed_quantity: (f64::from(trade.side.sign())) * trade.quantity as f64,
            kind: run,
            until: exit.map(|exit| exit.date).or(contract.expiry()),
            contract,
            entry_second: second_of(trade.entry_ts)?,
            entry_date: trade.entry_date,
            entry_price: trade.entry_price,
            entry_fill: trade.entry_fill_id,
            exit,
        })
    }

    pub fn within_a_day(self) -> Self {
        Self {
            until: Some(self.exit.map_or(self.entry_date, |exit| exit.date)),
            ..self
        }
    }

    pub fn held_on(&self, date: Date) -> bool {
        self.entry_date <= date && self.until.is_none_or(|until| until >= date)
    }

    pub fn carried_past(&self, date: Date) -> bool {
        self.entry_date <= date && self.until.is_none_or(|until| until > date)
    }

    pub fn is_option(&self) -> bool {
        matches!(self.contract, Contract::Option { .. })
    }

    pub fn expiry(&self) -> Option<Date> {
        self.contract.expiry()
    }

    pub fn instrument(&self) -> InstrumentKind {
        match &self.contract {
            Contract::Option { .. } => InstrumentKind::option_on(self.kind),
            Contract::Quoted { expiry: None, .. } => InstrumentKind::Equity,
            Contract::Quoted { .. } => InstrumentKind::future_on(self.kind),
        }
    }

    pub fn open_after(&self, fill: u32) -> bool {
        self.entry_fill <= fill
            && self
                .exit
                .is_none_or(|exit| exit.fill.is_none_or(|closing| closing > fill))
    }
}
