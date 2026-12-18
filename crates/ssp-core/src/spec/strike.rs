use super::candle_delta::{CandleRead, candle_deltas};
use super::decimal::PPB_OF_ONE;
use super::document::{ChainPick, Direction, OptionSide, Selection, SelectionPrice, StrikeRule};
use super::floor::{Floor, UNDER_MIN_PREMIUM};
use super::values::{ParamOr, Ratio};
use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::greeks::{Unknown, frame_pricing};
use crate::instrument::KeyError;
use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::view::Snapshot;
use crate::view::atm::NoAtm;

#[derive(Debug, Clone, Copy)]
pub struct Selecting<'a> {
    pub price: SelectionPrice,
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
    pub wing: bool,
    pub candle: Option<CandleRead<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unresolved {
    NoSpot,
    AtmOffAxis,
    NoStrike,
    NotListed,
    NoPrice,
    Key(KeyError),
    NoLotSize,
    TooManyLots,
    NoRiskFreeRate,
    NoDelta,
    LevelUnknown,
    UnderMinPremium(Floor),
}

impl Unresolved {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoSpot => "no_spot",
            Self::AtmOffAxis => "atm_off_axis",
            Self::NoStrike => "no_strike",
            Self::NotListed => "strike_not_listed",
            Self::NoPrice => "price_unknown",
            Self::Key(error) => error.code(),
            Self::NoLotSize => "lot_size_unknown",
            Self::TooManyLots => "too_many_lots",
            Self::NoRiskFreeRate => "no_risk_free_rate",
            Self::NoDelta => "delta_unknown",
            Self::LevelUnknown => "level_unknown",
            Self::UnderMinPremium(_) => UNDER_MIN_PREMIUM,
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
    selecting: &Selecting<'_>,
) -> Result<usize, Unresolved> {
    let paise = |value: &ParamOr<i64>| value.literal().ok_or(Unresolved::NoStrike);
    match rule {
        StrikeRule::StrikeType { selection } => by_selection(snapshot, *selection, side),
        StrikeRule::PremiumRange {
            lower_paise,
            upper_paise,
        } => {
            let bounds = paise(lower_paise)?..=paise(upper_paise)?;
            let atm = atm_strike(snapshot)?;
            let inside = |(_, price): &(usize, i64)| bounds.contains(price);
            nearest_atm(snapshot, side, selecting, atm, inside)
        }
        StrikeRule::ClosestPremium {
            target_paise,
            max_deviation_paise,
        } => {
            let target = paise(target_paise)?;
            let deviation = max_deviation_paise.as_ref().map(paise).transpose()?;
            closest_premium(snapshot, side, selecting, target, deviation)
        }
        StrikeRule::PremiumGte { threshold_paise } => {
            let threshold = paise(threshold_paise)?;
            let priced = priced(snapshot, side, selecting)?;
            let mut at_or_above = priced.iter().filter(|(_, price)| *price >= threshold);
            let farthest = match side {
                OptionSide::Ce => at_or_above.next_back(),
                OptionSide::Pe => at_or_above.next(),
            };
            farthest
                .map(|(position, _)| *position)
                .ok_or(Unresolved::NoStrike)
        }
        StrikeRule::PremiumLte { threshold_paise } => {
            let threshold = paise(threshold_paise)?;
            let atm = atm_strike(snapshot)?;
            let at_or_below = |(_, price): &(usize, i64)| *price <= threshold;
            nearest_atm(snapshot, side, selecting, atm, at_or_below)
        }
        StrikeRule::StraddleWidth {
            multiplier,
            direction,
        } => {
            let multiplier = multiplier.literal().ok_or(Unresolved::NoStrike)?;
            straddle_width(snapshot, side, selecting.price, multiplier, *direction)
        }
        StrikeRule::ClosestDelta { target } => {
            let target = target.literal().ok_or(Unresolved::NoStrike)?.value();
            let deltas = deltas(snapshot, side, selecting)?;
            let nearest = deltas
                .iter()
                .min_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()));
            nearest
                .map(|(position, _)| *position)
                .ok_or(Unresolved::NoDelta)
        }
        StrikeRule::DeltaRange { lower, upper } => {
            let lower = lower.literal().ok_or(Unresolved::NoStrike)?.value();
            let upper = upper.literal().ok_or(Unresolved::NoStrike)?.value();
            let middle = (lower + upper) / 2.0;
            let deltas = deltas(snapshot, side, selecting)?;
            let nearest = deltas
                .iter()
                .filter(|(_, delta)| (lower..=upper).contains(delta))
                .min_by(|a, b| (a.1 - middle).abs().total_cmp(&(b.1 - middle).abs()));
            nearest
                .map(|(position, _)| *position)
                .ok_or(Unresolved::NoStrike)
        }
        StrikeRule::ExactStrike { strike_paise } => listed(snapshot, strike_paise),
        StrikeRule::ChainPick { pick, .. } => match pick {
            ChainPick::Offset { steps } => {
                let atm = atm_position(snapshot)?;
                let steps = paise(steps)?;
                let moved = i64::try_from(atm)
                    .ok()
                    .and_then(|atm| atm.checked_add(steps));
                moved
                    .and_then(|position| usize::try_from(position).ok())
                    .filter(|position| *position < snapshot.strikes().len())
                    .ok_or(Unresolved::NoStrike)
            }
            ChainPick::Exact { strike_paise } => listed(snapshot, strike_paise),
        },
    }
}

fn by_selection(
    snapshot: &Snapshot<'_>,
    selection: Selection,
    side: OptionSide,
) -> Result<usize, Unresolved> {
    let atm = atm_position(snapshot)?;
    let width = snapshot.strikes().len();
    let below = |steps: u8| atm.checked_sub(usize::from(steps));
    let above = |steps: u8| Some(atm + usize::from(steps)).filter(|at| *at < width);
    let position = match (selection, side) {
        (Selection::Atm, _) => Some(atm),
        (Selection::Itm(steps), OptionSide::Ce) | (Selection::Otm(steps), OptionSide::Pe) => {
            below(steps)
        }
        (Selection::Itm(steps), OptionSide::Pe) | (Selection::Otm(steps), OptionSide::Ce) => {
            above(steps)
        }
    };
    position.ok_or(Unresolved::NoStrike)
}

fn listed(snapshot: &Snapshot<'_>, strike_paise: &ParamOr<i64>) -> Result<usize, Unresolved> {
    strike_paise
        .literal()
        .and_then(|strike| snapshot.position_of(strike))
        .ok_or(Unresolved::NotListed)
}

fn atm_position(snapshot: &Snapshot<'_>) -> Result<usize, Unresolved> {
    snapshot.atm_or_why().map_err(|no_atm| match no_atm {
        NoAtm::OffAxis => Unresolved::AtmOffAxis,
        NoAtm::NoSpot | NoAtm::NoStrikes => Unresolved::NoSpot,
    })
}

fn atm_strike(snapshot: &Snapshot<'_>) -> Result<i64, Unresolved> {
    let atm = atm_position(snapshot)?;
    Ok(snapshot.strikes()[atm])
}

fn priced(
    snapshot: &Snapshot<'_>,
    side: OptionSide,
    selecting: &Selecting<'_>,
) -> Result<Vec<(usize, i64)>, Unresolved> {
    let chain = chain_side(side);
    let known: Vec<(usize, i64)> = (0..snapshot.strikes().len())
        .filter_map(|position| {
            let price = ranked_price(snapshot, chain, position, selecting.price)?;
            Some((position, price))
        })
        .collect();
    if known.is_empty() {
        return Err(Unresolved::NoPrice);
    }
    let atm = match selecting.wing {
        true => Some(atm_strike(snapshot)?),
        false => None,
    };
    let beyond = |position: usize| {
        let strike = snapshot.strikes()[position];
        atm.is_none_or(|atm| match side {
            OptionSide::Ce => strike > atm,
            OptionSide::Pe => strike < atm,
        })
    };
    Ok(known
        .into_iter()
        .filter(|(position, _)| opens(snapshot, chain, *position) && beyond(*position))
        .collect())
}

fn ranked_price(
    snapshot: &Snapshot<'_>,
    side: Side,
    position: usize,
    price: SelectionPrice,
) -> Option<i64> {
    let untraded = snapshot.held_quantity(side, QuantityField::Volume, position) == Some(0);
    if price == SelectionPrice::Ltp && untraded {
        return None;
    }
    selection_price(snapshot, side, position, price)
}

fn opens(snapshot: &Snapshot<'_>, side: Side, position: usize) -> bool {
    snapshot.held_quantity(side, QuantityField::Oi, position) != Some(0)
}

fn nearest_atm(
    snapshot: &Snapshot<'_>,
    side: OptionSide,
    selecting: &Selecting<'_>,
    atm: i64,
    keep: impl Fn(&(usize, i64)) -> bool,
) -> Result<usize, Unresolved> {
    priced(snapshot, side, selecting)?
        .into_iter()
        .filter(keep)
        .map(|(position, _)| position)
        .min_by_key(|position| from_atm(snapshot, side, atm, *position))
        .ok_or(Unresolved::NoStrike)
}

fn from_atm(snapshot: &Snapshot<'_>, side: OptionSide, atm: i64, position: usize) -> (u64, i64) {
    let strike = snapshot.strikes()[position];
    let inward = match side {
        OptionSide::Ce => -strike,
        OptionSide::Pe => strike,
    };
    (strike.abs_diff(atm), inward)
}

fn closest_premium(
    snapshot: &Snapshot<'_>,
    side: OptionSide,
    selecting: &Selecting<'_>,
    target: i64,
    deviation: Option<i64>,
) -> Result<usize, Unresolved> {
    let atm = atm_strike(snapshot)?;
    let near =
        |price: i64| deviation.is_none_or(|most| price.abs_diff(target) <= most.unsigned_abs());
    priced(snapshot, side, selecting)?
        .into_iter()
        .min_by_key(|(position, price)| {
            (
                price.abs_diff(target),
                from_atm(snapshot, side, atm, *position),
            )
        })
        .filter(|(_, price)| near(*price))
        .map(|(position, _)| position)
        .ok_or(Unresolved::NoStrike)
}

fn straddle_width(
    snapshot: &Snapshot<'_>,
    side: OptionSide,
    price: SelectionPrice,
    multiplier: Ratio,
    direction: Direction,
) -> Result<usize, Unresolved> {
    let atm = atm_position(snapshot)?;
    let leg = |side| ranked_price(snapshot, side, atm, price).ok_or(Unresolved::NoPrice);
    let straddle = i128::from(leg(Side::Call)?) + i128::from(leg(Side::Put)?);
    let one = i128::from(PPB_OF_ONE);
    let width = straddle * i128::from(multiplier.0);
    let centre = i128::from(snapshot.strikes()[atm]) * one;
    let target = match direction {
        Direction::Up => centre + width,
        Direction::Down => centre - width,
    };
    let scaled = |strike: &i64| i128::from(*strike) * one;
    let strikes = snapshot.strikes();
    let inside = strikes
        .first()
        .zip(strikes.last())
        .is_some_and(|(first, last)| (scaled(first)..=scaled(last)).contains(&target));
    if !inside {
        return Err(Unresolved::NoStrike);
    }
    let chain = chain_side(side);
    (0..strikes.len())
        .filter(|position| ranked_price(snapshot, chain, *position, price).is_some())
        .filter(|position| opens(snapshot, chain, *position))
        .min_by_key(|position| scaled(&strikes[*position]).abs_diff(target))
        .ok_or(Unresolved::NoStrike)
}

fn deltas(
    snapshot: &Snapshot<'_>,
    side: OptionSide,
    selecting: &Selecting<'_>,
) -> Result<Vec<(usize, f64)>, Unresolved> {
    if let Some(read) = selecting.candle {
        return candle_deltas(snapshot, chain_side(side), selecting, read);
    }
    let pricing =
        frame_pricing(snapshot, selecting.rates, selecting.sessions).map_err(|why| match why {
            Unknown::NoRiskFreeRate => Unresolved::NoRiskFreeRate,
            _ => Unresolved::NoDelta,
        })?;
    let chain = chain_side(side);
    let known: Vec<(usize, f64)> = (0..snapshot.strikes().len())
        .filter_map(|position| {
            let greeks = pricing.greeks(snapshot, chain, position).ok()?;
            Some((position, greeks.delta.abs()))
        })
        .collect();
    if known.is_empty() {
        return Err(Unresolved::NoDelta);
    }
    Ok(known)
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/strike_rules.rs"]
mod rule_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/strike_traded.rs"]
mod traded_tests;
