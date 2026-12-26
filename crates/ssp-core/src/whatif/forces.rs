use crate::archive::chain::columns::Side;
use crate::greeks::black76;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::price::Contract;
use crate::whatif::rules::Premiums;
use std::array::from_fn;

const FORCES: usize = 5;
const INDEX: usize = 0;
const TIME: usize = 1;
const VOLATILITY: usize = 2;
const SMILE: usize = 3;
const FUTURES_GAP: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub moment: Moment,
    pub gap: f64,
    pub height: f64,
    pub beside: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shares {
    pub index: f64,
    pub gamma: f64,
    pub time: f64,
    pub volatility: f64,
    pub smile: f64,
    pub futures_gap: f64,
}

impl Shares {
    pub fn plus(self, more: Self) -> Self {
        Self {
            index: self.index + more.index,
            gamma: self.gamma + more.gamma,
            time: self.time + more.time,
            volatility: self.volatility + more.volatility,
            smile: self.smile + more.smile,
            futures_gap: self.futures_gap + more.futures_gap,
        }
    }
}

type Come = [bool; FORCES];

#[derive(Debug, Clone, Copy)]
struct Point {
    moment: Moment,
    forward: f64,
    sigma: f64,
}

fn averaged(settling: Settling) -> (f64, f64) {
    match settling {
        Settling::Whole => (1.0, 0.0),
        Settling::Part { left, mean } => (left, (1.0 - left) * mean),
    }
}

fn averaging(settling: Settling, fixed: f64) -> Settling {
    match settling {
        Settling::Whole => Settling::Whole,
        Settling::Part { left, .. } => Settling::Part {
            left,
            mean: fixed / (1.0 - left),
        },
    }
}

fn point(from: &Stand, to: &Stand, come: Come) -> Point {
    let of = |force: usize| if come[force] { to } else { from };
    let (then, now) = (from.moment, to.moment);
    let ((open, stood), (left, fixed)) = (averaged(then.settling), averaged(now.settling));
    let entered = match come[INDEX] {
        true => fixed - stood,
        false => (open - left) * then.index,
    };
    let entered = entered * if come[FUTURES_GAP] { 1.0 } else { from.gap };
    let index = of(INDEX).moment.index;
    let ahead = index * of(FUTURES_GAP).gap;
    let (settling, forward) = match come[TIME] {
        true => (averaging(now.settling, stood + entered), ahead),
        false => (then.settling, (entered + left * ahead) / open),
    };
    Point {
        moment: Moment {
            index,
            settling,
            ..of(TIME).moment
        },
        forward,
        sigma: of(VOLATILITY).height + of(SMILE).beside,
    }
}

impl Point {
    fn price(&self, of: Contract) -> Option<f64> {
        let premiums = Premiums::of(&self.moment, self.forward, of.side, of.strike);
        (self.sigma > 0.0).then(|| premiums.at(self.sigma))?
    }

    fn by_delta(&self, of: Contract, to: &Self) -> Option<f64> {
        let (now, then) = (self.moment, to.moment);
        let rest = |at: &Moment| at.settling.strike(of.strike);
        match Premiums::of(&now, self.forward, of.side, of.strike) {
            Premiums::Alive { share, yearly, .. } => {
                let (strike, yearly) = (rest(&now), self.sigma * yearly);
                let forward = self.forward;
                let one = black76(of.side, forward, strike, now.years, now.rate, yearly).ok()?;
                let by_strike = (one.price - forward * one.delta) / strike;
                let moved = one.delta * (to.forward - forward);
                Some(share * (moved + by_strike * (rest(&then) - strike)))
            }
            Premiums::Exercised(worth) if worth <= 0.0 => Some(0.0),
            Premiums::Exercised(_) => {
                let settles = |at: &Self| at.moment.settling.forward(at.forward);
                let discount = (-now.rate * now.years).exp();
                let moved = discount * (settles(to) - settles(self));
                Some(match of.side {
                    Side::Call => moved,
                    Side::Put => -moved,
                })
            }
        }
    }
}

pub fn shares(of: Contract, from: &Stand, to: &Stand) -> Option<Shares> {
    let order: [usize; FORCES] = from_fn(|at| at);
    let reverse: [usize; FORCES] = from_fn(|at| FORCES - 1 - at);
    let mut added = [0.0; FORCES];
    let mut gamma = 0.0;
    for order in [order, reverse] {
        let mut come = [false; FORCES];
        let mut before = point(from, to, come);
        for force in order {
            come[force] = true;
            let after = point(from, to, come);
            let changed = after.price(of)? - before.price(of)?;
            added[force] += changed / 2.0;
            if force == INDEX {
                gamma += (changed - before.by_delta(of, &after)?) / 2.0;
            }
            before = after;
        }
    }
    Some(Shares {
        index: added[INDEX],
        gamma,
        time: added[TIME],
        volatility: added[VOLATILITY],
        smile: added[SMILE],
        futures_gap: added[FUTURES_GAP],
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/forces.rs"]
mod tests;
