use crate::archive::layout::MatrixKind;
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use crate::exposure::holding::{self, Holding, date_of, second_of};
use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use crate::span::table::Contract;
use crate::tables::InstrumentKind;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leaving {
    pub second: u64,
    pub date: Date,
    pub price: Option<i64>,
    pub settled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub trade: u32,
    pub underlying: String,
    pub kind: UnderlyingKind,
    pub contract: Option<Contract>,
    pub quantity: i64,
    pub entry_second: u64,
    pub entry_date: Date,
    pub entry_price: i64,
    pub leaving: Option<Leaving>,
}

fn kind_of(contract: &holding::Contract) -> UnderlyingKind {
    match contract {
        holding::Contract::Quoted {
            kind: MatrixKind::Stocks,
            ..
        } => UnderlyingKind::Stock,
        _ => UnderlyingKind::Index,
    }
}

fn contract_of(trade: &Trade, held: &holding::Contract) -> Option<Contract> {
    match held {
        holding::Contract::Option { strike, expiry, .. } => Some(Contract::Option {
            expiry: *expiry,
            side: trade.option_type?,
            strike: *strike,
        }),
        holding::Contract::Quoted { expiry, .. } => {
            expiry.map(|expiry| Contract::Future { expiry })
        }
    }
}

fn leaving_of(trade: &Trade) -> Option<Leaving> {
    let second = second_of(trade.exit_ts?)?;
    Some(Leaving {
        second,
        date: date_of(second)?,
        price: trade.exit_price,
        settled: trade.exit_reason == FillReason::Expiry,
    })
}

impl Position {
    pub fn of(trade: &Trade) -> Option<Self> {
        let holding = Holding::of(trade)?;
        Some(Self {
            trade: holding.trade,
            underlying: trade.underlying.clone(),
            kind: kind_of(&holding.contract),
            contract: contract_of(trade, &holding.contract),
            quantity: i64::from(trade.side.sign()) * trade.quantity,
            entry_second: holding.entry_second,
            entry_date: holding.entry_date,
            entry_price: holding.entry_price,
            leaving: leaving_of(trade),
        })
    }

    pub fn exchange(&self) -> Option<Exchange> {
        exchange_of(self.kind, &self.underlying)
    }

    pub fn expiry(&self) -> Option<Date> {
        self.contract.map(|contract| contract.expiry())
    }

    pub fn instrument(&self) -> InstrumentKind {
        match (self.contract, self.kind) {
            (None, _) => InstrumentKind::Equity,
            (Some(Contract::Option { .. }), _) => InstrumentKind::IndexOption,
            (Some(Contract::Future { .. }), UnderlyingKind::Index) => InstrumentKind::IndexFuture,
            (Some(Contract::Future { .. }), UnderlyingKind::Stock) => InstrumentKind::StockFuture,
        }
    }

    pub fn is_option(&self) -> bool {
        self.contract.is_some_and(|contract| contract.is_option())
    }

    pub fn is_stock_derivative(&self) -> bool {
        self.kind == UnderlyingKind::Stock && self.contract.is_some()
    }

    pub fn is_long_option_carried_into(&self, date: Date) -> bool {
        self.is_option() && self.quantity > 0 && self.entry_date < date
    }

    pub fn held_on(&self, date: Date) -> bool {
        let left = self.leaving.is_some_and(|leaving| leaving.date < date);
        let expired = self.expiry().is_some_and(|expiry| expiry < date);
        self.entry_date <= date && !left && !expired
    }

    pub fn leaves_on(&self, date: Date) -> Option<Leaving> {
        self.leaving.filter(|leaving| leaving.date == date)
    }
}
