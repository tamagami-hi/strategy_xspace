use crate::replay::book::{Contract, Leg};
use crate::replay::payoff_market::{Cause, Market, Tables};
use crate::replay::refusal::Refusal;
use ssp_core::archive::chain::columns::Side as ChainSide;
use ssp_core::exchange::Exchange;
use ssp_core::greeks::{MS_PER_YEAR, black76};
use ssp_core::payoff::{Position, Shape};
use ssp_core::tables::SessionRow;
use time::Date;

const PAISE: f64 = 100.0;
const AFTER_HORIZON: &str =
    "an option expires after the horizon, which a future's earlier expiry sets";
const NO_SPOT: &str = "the spot is unknown at the second";

pub struct HeldLeg {
    pub leg: Leg,
    pub future: Option<Result<i64, Refusal>>,
}

pub struct PayoffBook {
    pub second: u64,
    pub legs: Vec<HeldLeg>,
    pub underlying: String,
    pub date: Date,
    pub exchange: Option<Exchange>,
    pub sessions: Vec<SessionRow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
    pub delta: f64,
    pub gamma: f64,
    pub theta: f64,
    pub vega: f64,
}

impl Figures {
    const NONE: Self = Self {
        delta: 0.0,
        gamma: 0.0,
        theta: 0.0,
        vega: 0.0,
    };

    fn plus(self, other: Self) -> Self {
        Self {
            delta: self.delta + other.delta,
            gamma: self.gamma + other.gamma,
            theta: self.theta + other.theta,
            vega: self.vega + other.vega,
        }
    }

    pub fn total(each: impl Iterator<Item = Option<Self>>) -> Option<Self> {
        each.into_iter()
            .try_fold(Self::NONE, |sum, one| Some(sum.plus(one?)))
    }
}

pub struct Priced<'b> {
    pub held: &'b HeldLeg,
    pub open_lots: i64,
    pub units: f64,
    pub realised: Option<i64>,
    pub iv: Option<Result<f64, Cause>>,
    pub iv_other_side: bool,
    pub greeks: Result<Figures, Cause>,
}

impl PayoffBook {
    pub fn options(&self) -> Vec<(ChainSide, i64)> {
        let legs = self.legs.iter();
        legs.filter_map(|held| option_side(&held.leg)).collect()
    }
}

pub fn open_lots_at(leg: &Leg, second: u64) -> i64 {
    let exits = leg.exits.iter().filter(|exit| exit.second <= second);
    leg.lots - exits.map(|exit| exit.lots).sum::<i64>()
}

pub fn realised_at(leg: &Leg, second: u64) -> Option<i64> {
    let mut exits = leg.exits.iter().filter(|exit| exit.second <= second);
    exits.try_fold(0_i64, |sum, exit| {
        sum.checked_add(leg.pnl_at(exit.price_paise, exit.lots)?)
    })
}

fn units_of(leg: &Leg, open_lots: i64) -> f64 {
    (leg.quantity(open_lots) * i64::from(leg.side.sign())) as f64
}

pub(in crate::replay) fn option_side(leg: &Leg) -> Option<(ChainSide, i64)> {
    match leg.instrument.contract {
        Contract::Option { side, strike_paise } => Some((side, strike_paise)),
        Contract::Future => None,
    }
}

fn scaled(values: ssp_core::greeks::Values, units: f64) -> Figures {
    Figures {
        delta: values.delta * units,
        gamma: values.gamma * units,
        theta: values.theta * units,
        vega: values.vega * units,
    }
}

pub fn priced<'b>(held: &'b HeldLeg, second: u64, market: &Market) -> Priced<'b> {
    let leg = &held.leg;
    let open_lots = open_lots_at(leg, second);
    let units = units_of(leg, open_lots);
    let iv_other_side =
        option_side(leg).is_some_and(|(side, strike)| market.takes_the_other_side(side, strike));
    let (iv, greeks) = match option_side(leg) {
        _ if open_lots == 0 => (None, Ok(Figures::NONE)),
        None => {
            let future = held.future.as_ref().map(|price| price.as_ref().map(|_| ()));
            let greeks = match future {
                Some(Err(refusal)) => Err(refused(refusal)),
                _ => Ok(Figures {
                    delta: units,
                    ..Figures::NONE
                }),
            };
            (None, greeks)
        }
        Some((side, strike)) => {
            let iv = market.iv(side, strike);
            let greeks = option_greeks(market, side, strike, iv.clone(), units);
            (Some(iv), greeks)
        }
    };
    Priced {
        held,
        open_lots,
        units,
        realised: realised_at(leg, second),
        iv,
        iv_other_side: iv_other_side && open_lots != 0,
        greeks,
    }
}

fn option_greeks(
    market: &Market,
    side: ChainSide,
    strike: i64,
    iv: Result<f64, Cause>,
    units: f64,
) -> Result<Figures, Cause> {
    let iv = iv?;
    let (forward, years) = (market.forward.clone()?, market.years.clone()?);
    let rate = market.rate.clone()?.value;
    let values = black76(side, forward, strike as f64 / PAISE, years, rate, iv);
    values
        .map(|values| scaled(values, units))
        .map_err(Cause::of)
}

pub fn unit_delta(market: &Market, side: ChainSide, strike: i64) -> Option<f64> {
    let iv = market.iv(side, strike);
    let figures = option_greeks(market, side, strike, iv, 1.0).ok()?;
    Some(figures.delta)
}

fn refused(refusal: &Refusal) -> Cause {
    Cause {
        code: refusal.code(),
        words: refusal.words(),
    }
}

pub fn horizon(priced: &[Priced<'_>]) -> Option<Date> {
    priced
        .iter()
        .map(|one| one.held.leg.instrument.expiry)
        .min()
}

pub fn positions(
    priced: &[Priced<'_>],
    horizon: Date,
    tables: &Tables<'_>,
) -> Result<Vec<Position>, Cause> {
    let mut positions = Vec::new();
    for one in priced {
        let leg = &one.held.leg;
        let expiry = leg.instrument.expiry;
        let shape = match (option_side(leg), expiry == horizon) {
            (Some(_), false) => return Err(Cause::new("option_after_horizon", AFTER_HORIZON)),
            (Some((ChainSide::Call, strike)), true) => Shape::Call {
                strike: strike as f64 / PAISE,
            },
            (Some((ChainSide::Put, strike)), true) => Shape::Put {
                strike: strike as f64 / PAISE,
            },
            (None, true) => Shape::Linear { carry: 1.0 },
            (None, false) => Shape::Linear {
                carry: carry(tables, horizon, expiry)?,
            },
        };
        positions.push(Position {
            shape,
            units: one.units,
            entry: leg.entry_paise as f64 / PAISE,
        });
    }
    Ok(positions)
}

fn carry(tables: &Tables<'_>, horizon: Date, expiry: Date) -> Result<f64, Cause> {
    let rate = tables.rate()?.value;
    let (from, to) = (tables.close_ms(horizon)?, tables.close_ms(expiry)?);
    let years = to.saturating_sub(from) as f64 / MS_PER_YEAR;
    Ok((rate * years).exp())
}

pub fn today(one: &Priced<'_>, market: &Market, spot: f64) -> Result<f64, Cause> {
    let leg = &one.held.leg;
    if one.open_lots == 0 {
        return Ok(0.0);
    }
    let now = market.spot.ok_or_else(|| Cause::new("no_spot", NO_SPOT))?;
    let moved = spot / now;
    let value = match option_side(leg) {
        None => match &one.held.future {
            Some(Ok(price)) => *price as f64 / PAISE * moved,
            Some(Err(refusal)) => return Err(refused(refusal)),
            None => return Err(Cause::new("no_spot", NO_SPOT)),
        },
        Some((side, strike)) => {
            let iv = market.iv(side, strike)?;
            let (forward, years) = (market.forward.clone()?, market.years.clone()?);
            let rate = market.rate.clone()?.value;
            let strike = strike as f64 / PAISE;
            let values = black76(side, forward * moved, strike, years, rate, iv);
            values.map_err(Cause::of)?.price
        }
    };
    Ok(one.units * (value - leg.entry_paise as f64 / PAISE))
}
