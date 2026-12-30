use crate::archive::chain::columns::Side;
use crate::whatif::form::Way;
use crate::whatif::here::{Here, Volatility, When};
use crate::whatif::judge::JUDGED_WITHIN;
use crate::whatif::peak::Untold;
use crate::whatif::price::Contract;

const TRIES: u32 = 60;
const HALVINGS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reached {
    pub share: f64,
    pub at_the_first: bool,
}

pub(super) fn first_reaching(
    (from, to): (f64, f64),
    reaches: impl Fn(f64) -> Result<bool, Untold>,
) -> Result<Reached, Untold> {
    let mut short = from;
    for at in 0..=TRIES {
        let mut enough = from + (to - from) * f64::from(at) / f64::from(TRIES);
        if !reaches(enough)? {
            short = enough;
            continue;
        }
        for _ in 0..HALVINGS {
            let half = (short + enough) / 2.0;
            match reaches(half)? {
                true => enough = half,
                false => short = half,
            }
        }
        return Ok(Reached {
            share: enough,
            at_the_first: at == 0,
        });
    }
    Err(Untold::OutOfReach)
}

pub fn lifts(side: Side) -> Way {
    match side {
        Side::Put => Way::Fall,
        Side::Call => Way::Rise,
    }
}

pub fn ways_of(legs: &[Contract]) -> impl Iterator<Item = Way> {
    let lifted = |way: Way| legs.iter().any(|leg| lifts(leg.side) == way);
    Way::ALL.into_iter().filter(move |way| lifted(*way))
}

impl Here<'_> {
    pub fn needs(
        &self,
        legs: &[Contract],
        wanted: f64,
        (when, volatility): (When, Volatility),
        way: Way,
    ) -> Result<f64, Untold> {
        if when == When::Settled {
            return settled(legs, wanted, way);
        }
        let now = self.index();
        let outer = match way {
            Way::Fall => -JUDGED_WITHIN,
            Way::Rise => JUDGED_WITHIN,
        };
        let strike = legs.first().ok_or(Untold::NoPrice)?.strike;
        let own = strike / now - 1.0;
        let is_both = ways_of(legs).count() == Way::ALL.len();
        let inner = match is_both {
            true => own.clamp(-JUDGED_WITHIN, JUDGED_WITHIN),
            false => -outer,
        };
        let found = first_reaching((inner, outer), |share| {
            let index = now * (1.0 + share);
            Ok(self.worth(legs, (index, when), volatility)? >= wanted)
        })?;
        match found.at_the_first {
            true if is_both && inner == own => Err(Untold::AtEveryLevel),
            true => Err(Untold::OutOfReach),
            false => Ok(now * (1.0 + found.share)),
        }
    }
}

fn settled(legs: &[Contract], wanted: f64, way: Way) -> Result<f64, Untold> {
    let its = legs.iter().find(|leg| lifts(leg.side) == way);
    let strike = its.ok_or(Untold::NoPrice)?.strike;
    let level = match way {
        Way::Fall => strike - wanted,
        Way::Rise => strike + wanted,
    };
    let level = Some(level).filter(|level| *level > 0.0);
    level.ok_or(Untold::OutOfReach)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/needed.rs"]
mod tests;
