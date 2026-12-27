use crate::greeks::{Values, black76};
use crate::whatif::average::Moment;
use crate::whatif::behind::Behind;
use crate::whatif::between::rule_after;
use crate::whatif::cut::{Cut, Point};
use crate::whatif::errors::Dialled;
use crate::whatif::form::Way;
use crate::whatif::known::Known;
use crate::whatif::price::{Contract, LONGEST, alone};
use crate::whatif::rules::{Ahead, Alone, Dials, Rule, predict};
use crate::whatif::spot::MINUTE;
use crate::whatif::still::{Premium, Still};

const AT_ONCE: f64 = 1.0;
const A_POINT: f64 = 0.01;
const FIRST_TRY: f64 = 0.0005;
const FURTHEST: f64 = 0.05;
const FAR: f64 = 1e9;
const HALVINGS: usize = 50;
pub const MEASURED_AHEAD: u64 = 135;

pub struct Steps<'a> {
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub dialled: &'a dyn Dialled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub held: Option<f64>,
    pub with_the_smile: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Makes {
    pub up: Option<f64>,
    pub down: Option<f64>,
}

impl Steps<'_> {
    fn cut(&self) -> &Cut {
        self.known.cut()
    }

    fn smile(&self) -> Cut {
        let mut cut = self.cut().clone();
        let ends = [cut.points.first(), cut.points.last()].map(Option::<&Point>::copied);
        if let [Some(first), Some(last)] = ends {
            cut.points.insert(0, Point { x: -FAR, ..first });
            cut.points.push(Point { x: FAR, ..last });
        }
        cut
    }

    fn rule(&self, minutes: f64, way: Way, to: Moment) -> Option<Rule> {
        let place = (self.behind.group(self.minute()), way);
        let moved = Ahead::new(self.cut(), to).usual_days();
        let known = (self.known.evening().vix, moved);
        rule_after(minutes.min(LONGEST), self.dialled, place, known)
    }

    fn minute(&self) -> usize {
        ((self.known.second() - self.known.hours().open) / MINUTE) as usize
    }

    pub(super) fn time_alone(&self) -> Option<Rule> {
        let bend = alone(self.rule(AT_ONCE, Way::Fall, self.cut().moment))?.bend;
        Some(Rule::Blend(Dials {
            alone: Alone {
                bend,
                ..Alone::NOTHING
            },
            answer: 0.0,
        }))
    }

    fn still(&self) -> Option<Still<'_>> {
        Some(Still::new(self.cut(), self.time_alone()?))
    }

    pub fn premium(&self, of: Contract) -> Option<Premium> {
        self.still()?.premium(of.side, of.strike)
    }

    pub fn takes(&self, of: Contract, second: u64) -> Option<f64> {
        let within = second > self.known.second() && second <= self.behind.settles();
        let standing = within.then(|| self.behind.standing(self.cut(), second))?;
        self.still()?.takes(standing, of.side, of.strike)
    }

    pub fn moved(&self, of: Contract, by: f64) -> Moved {
        let now = self.cut().moment;
        let to = Moment {
            index: now.index + by,
            ..now
        };
        let smile = self.smile();
        let price = |rule: Rule, to: Moment| predict(&smile, rule, to, of.side, of.strike);
        let gained = |rule: Rule| Some(price(rule, to)? - price(Rule::Keeps, now)?);
        Moved {
            held: gained(Rule::Keeps),
            with_the_smile: self.rule(AT_ONCE, Way::of(0.0, by), to).and_then(gained),
        }
    }

    pub fn by_a_point(&self, of: Contract) -> Option<f64> {
        let now = self.cut().moment;
        let ahead = Ahead::new(self.cut(), now);
        let sigma = ahead.sigma(of.strike, Rule::Keeps)?;
        let more = sigma + A_POINT * (now.years / now.tau).sqrt();
        let [then, now] = [more, sigma].map(|sigma| ahead.price(of.side, of.strike, sigma));
        Some(then? - now?)
    }

    pub fn by_the_formula(&self, of: Contract) -> Option<(f64, Values)> {
        let now = self.cut().moment;
        let sigma = Ahead::new(self.cut(), now).sigma(of.strike, Rule::Keeps)?;
        let yearly = sigma * (now.tau / now.years).sqrt();
        let (share, rest) = (now.settling.share(), now.settling.strike(of.strike));
        let (forward, rate) = (self.cut().forward, now.rate);
        let one = black76(of.side, forward, rest, now.years, rate, yearly).ok()?;
        let values = Values {
            price: share * one.price,
            delta: share * one.delta,
            gamma: share * one.gamma,
            theta: share * one.theta,
            vega: share * one.vega,
            rho: share * one.rho,
        };
        Some((yearly, values))
    }

    pub fn worth_at(&self, of: Contract, index: f64, second: u64) -> Option<f64> {
        let within = second >= self.known.second() && second <= self.behind.settles();
        let standing = within.then(|| self.behind.standing(self.cut(), second))?;
        let to = Moment { index, ..standing };
        let minutes = (second - self.known.second()) as f64 / MINUTE as f64;
        let way = Way::of(0.0, index - self.cut().moment.index);
        let rule = self.rule(minutes, way, to)?;
        predict(&self.smile(), rule, to, of.side, of.strike)
    }

    pub fn makes_good(&self, legs: &[Contract], minutes: u64) -> Makes {
        let second = self.known.second() + minutes * MINUTE;
        let to = |way: Way| self.makes((legs, way), (minutes, second));
        Makes {
            up: to(Way::Rise),
            down: to(Way::Fall),
        }
    }

    fn makes(&self, (legs, way): (&[Contract], Way), (minutes, second): (u64, u64)) -> Option<f64> {
        let now = self.cut().moment;
        let smile = self.smile();
        let worth = |rule: Rule, to: Moment| {
            let each = legs.iter();
            each.map(|leg| predict(&smile, rule, to, leg.side, leg.strike))
                .sum::<Option<f64>>()
        };
        let wanted = worth(Rule::Keeps, now)?;
        let standing = self.behind.standing(self.cut(), second);
        let sign = if way == Way::Fall { -1.0 } else { 1.0 };
        let price = |share: f64| {
            let to = Moment {
                index: now.index * (1.0 + sign * share),
                ..standing
            };
            worth(self.rule(minutes as f64, way, to)?, to)
        };
        if price(0.0)? >= wanted {
            return Some(0.0);
        }
        let (mut short, mut enough) = (0.0, FIRST_TRY);
        while price(enough)? < wanted {
            if enough >= FURTHEST {
                return None;
            }
            (short, enough) = (enough, (2.0 * enough).min(FURTHEST));
        }
        for _ in 0..HALVINGS {
            let half = (short + enough) / 2.0;
            match price(half)? >= wanted {
                true => enough = half,
                false => short = half,
            }
        }
        Some(sign * enough * now.index)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/steps.rs"]
mod tests;
