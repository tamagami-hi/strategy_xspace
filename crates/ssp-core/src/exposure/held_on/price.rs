use crate::archive::chain::columns::PriceField;
use crate::backtest::input::FillModel;
use crate::exposure::holding::Contract;
use crate::exposure::read::leg_of;
use crate::results::fills::Side;
use crate::view::{Holds, View};

pub const NO_FRAME: &str = "no_frame";
pub const NOT_LISTED: &str = "not_listed";
pub const NO_PRICE: &str = "no_price";
pub const NO_FILL_MODEL: &str = "no_fill_model";
pub const NO_CANDLE_SLIPPAGE: &str = "no_candle_slippage";
pub const BID: &str = "bid";
pub const ASK: &str = "ask";
pub const LTP: &str = "ltp";
pub const CLOSE: &str = "close";
pub const SETTLEMENT: &str = "settlement";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondsFill {
    Touch,
    Ltp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pricing {
    pub seconds: Option<SecondsFill>,
    pub candle_slippage: Option<u32>,
}

impl Pricing {
    pub fn of(fill_model: &str, candle_slippage: Option<u32>) -> Self {
        let seconds = match FillModel::from_name(fill_model) {
            Some(FillModel::NextTouch | FillModel::SameTouch) => Some(SecondsFill::Touch),
            Some(FillModel::Ltp) => Some(SecondsFill::Ltp),
            Some(FillModel::NextBarOpen) | None => None,
        };
        Self {
            seconds,
            candle_slippage,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Read {
    field: PriceField,
    basis: &'static str,
    moved: i64,
    against: Option<PriceField>,
}

fn read_of(pricing: Pricing, minute: bool, closing: Side) -> Result<Read, &'static str> {
    if minute {
        let slippage = i64::from(pricing.candle_slippage.ok_or(NO_CANDLE_SLIPPAGE)?);
        let moved = match closing {
            Side::Buy => slippage,
            Side::Sell => -slippage,
        };
        return Ok(Read {
            field: PriceField::Ltp,
            basis: CLOSE,
            moved,
            against: None,
        });
    }
    let touch = |field, basis, against| Read {
        field,
        basis,
        moved: 0,
        against: Some(against),
    };
    Ok(match (pricing.seconds.ok_or(NO_FILL_MODEL)?, closing) {
        (SecondsFill::Ltp, _) => Read {
            field: PriceField::Ltp,
            basis: LTP,
            moved: 0,
            against: None,
        },
        (SecondsFill::Touch, Side::Buy) => touch(PriceField::Ask, ASK, PriceField::Bid),
        (SecondsFill::Touch, Side::Sell) => touch(PriceField::Bid, BID, PriceField::Ask),
    })
}

fn field_at<D: Holds>(
    view: &View<'_, D>,
    contract: &Contract,
    field: PriceField,
    second: u64,
) -> Result<Option<i64>, &'static str> {
    match contract {
        Contract::Option {
            side,
            strike,
            expiry,
        } => {
            let chain = view.latest().filter(|chain| chain.second() == second);
            let chain = chain.ok_or(NO_FRAME)?;
            let listed = chain.expiry_date() == *expiry;
            let position = chain.position_of(*strike).filter(|_| listed);
            Ok(chain.price(*side, field, position.ok_or(NOT_LISTED)?))
        }
        Contract::Quoted {
            kind,
            symbol,
            expiry,
        } => {
            let day = view
                .matrix_latest(*kind)
                .filter(|day| day.second() == second);
            let day = day.ok_or(NO_FRAME)?;
            let row = day.row_of(symbol).ok_or(NOT_LISTED)?;
            let leg = leg_of(&day, row, *expiry).ok_or(NOT_LISTED)?;
            Ok(day.price(row, leg, field))
        }
    }
}

fn crossed(touch: i64, against: Option<i64>, closing: Side) -> bool {
    against.is_some_and(|other| match closing {
        Side::Buy => touch < other,
        Side::Sell => other < touch,
    })
}

pub fn price_at<D: Holds>(
    view: &View<'_, D>,
    contract: &Contract,
    (closing, second): (Side, u64),
    (pricing, minute): (Pricing, bool),
) -> Result<(i64, &'static str), &'static str> {
    let read = read_of(pricing, minute, closing)?;
    let found = field_at(view, contract, read.field, second)?;
    let price = found.ok_or(NO_PRICE)?;
    if let Some(against) = read.against {
        let other = field_at(view, contract, against, second)?;
        if crossed(price, other, closing) {
            return Err(NO_PRICE);
        }
    }
    let moved = price.checked_add(read.moved).filter(|price| *price > 0);
    Ok((moved.ok_or(NO_PRICE)?, read.basis))
}
