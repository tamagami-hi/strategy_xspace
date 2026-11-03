use super::document::{OptionSide, Selection, SelectionPrice, StrikeRule};
use crate::archive::chain::columns::{PriceField, Side};
use crate::view::Snapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unresolved {
    NoSpot,
    NoStrike,
    NotListed,
    NoPrice,
    NoSecurityId,
    NoLotSize,
    TooManyLots,
    InstrumentNotBuilt,
}

impl Unresolved {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoSpot => "no_spot",
            Self::NoStrike => "no_strike",
            Self::NotListed => "strike_not_listed",
            Self::NoPrice => "price_unknown",
            Self::NoSecurityId => "no_security_id",
            Self::NoLotSize => "lot_size_unknown",
            Self::TooManyLots => "too_many_lots",
            Self::InstrumentNotBuilt => "instrument_not_built",
        }
    }
}

pub fn chain_side(side: OptionSide) -> Side {
    match side {
        OptionSide::Ce => Side::Call,
        OptionSide::Pe => Side::Put,
    }
}

pub fn strike_position(
    snapshot: &Snapshot<'_>,
    rule: &StrikeRule,
    side: OptionSide,
) -> Result<usize, Unresolved> {
    match rule {
        StrikeRule::StrikeType { selection } => {
            let atm = snapshot.atm().ok_or(Unresolved::NoSpot)?;
            let width = snapshot.strikes().len();
            let below = |steps: u8| atm.checked_sub(usize::from(steps));
            let above = |steps: u8| Some(atm + usize::from(steps)).filter(|at| *at < width);
            let position = match (*selection, side) {
                (Selection::Atm, _) => Some(atm),
                (Selection::Itm(steps), OptionSide::Ce)
                | (Selection::Otm(steps), OptionSide::Pe) => below(steps),
                (Selection::Itm(steps), OptionSide::Pe)
                | (Selection::Otm(steps), OptionSide::Ce) => above(steps),
            };
            position.ok_or(Unresolved::NoStrike)
        }
        StrikeRule::ExactStrike { strike_paise } => strike_paise
            .literal()
            .and_then(|strike| snapshot.position_of(strike))
            .ok_or(Unresolved::NotListed),
    }
}

pub fn selection_price(
    snapshot: &Snapshot<'_>,
    side: Side,
    position: usize,
    price: SelectionPrice,
) -> Option<i64> {
    match price {
        SelectionPrice::Ltp => snapshot.price(side, PriceField::Ltp, position),
        SelectionPrice::Mid => {
            let bid = snapshot.price(side, PriceField::Bid, position)?;
            let ask = snapshot.price(side, PriceField::Ask, position)?;
            (ask >= bid).then(|| (bid + ask) / 2)
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/strike.rs"]
mod tests;
