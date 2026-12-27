use crate::archive::chain::columns::Side;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::behind::Behind;
use crate::whatif::between::rule_after;
use crate::whatif::cut::{Cut, Prices, cut};
use crate::whatif::errors::Dialled;
use crate::whatif::fast::last_fast_move;
use crate::whatif::forces::{Shares, Stand, shares};
use crate::whatif::form::Way;
use crate::whatif::judge::JUDGED_WITHIN;
use crate::whatif::known::Known;
use crate::whatif::played::PlayedDay;
use crate::whatif::price::{Contract, LONGEST, shown_paise};
use crate::whatif::rules::{Ahead, Rule, predict};
use crate::whatif::spot::MINUTE;
use crate::whatif::steps::{MEASURED_AHEAD, Steps};
use crate::whatif::still::Still;

const AT_ONCE: f64 = 1.0;
const TRIES: u32 = 60;
const HALVINGS: usize = 50;
const PAISE: f64 = 100.0;
const BACK_IN: [u64; 2] = [60, 120];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoPeak {
    #[error("no fast move has gone the way that lifts it")]
    NoFastMove,
    #[error("it has not traded since the move began")]
    NotTraded,
}

impl NoPeak {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoFastMove => "no_fast_move",
            Self::NotTraded => "not_traded_since_the_move_began",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Untold {
    OutOfReach,
    NoRule,
    NoPrice,
    NoSmile,
    PartOfTheSettlementIsKnown,
    NoIndex,
    TooLate,
    NotMeasuredSoFar,
}

impl Untold {
    pub fn name(self) -> &'static str {
        match self {
            Self::OutOfReach => "out_of_reach",
            Self::NoRule => "no_rule",
            Self::NoPrice => "no_price",
            Self::NoSmile => "no_smile",
            Self::PartOfTheSettlementIsKnown => "part_of_the_settlement_is_known",
            Self::NoIndex => "no_index",
            Self::TooLate => "too_late",
            Self::NotMeasuredSoFar => "not_measured_so_far_ahead",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reached {
    pub paise: i64,
    pub second: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Again {
    pub level_paise: i64,
    pub still_paise: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Went {
    pub index_paise: i64,
    pub time_paise: i64,
    pub cooled_paise: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worth {
    pub paise: i64,
    pub by_time_paise: Result<i64, Untold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackAt {
    pub second: u64,
    pub worth: Result<Worth, Untold>,
}

pub type Backs = [Option<BackAt>; BACK_IN.len() + 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peak {
    pub way: Way,
    pub both_sides: bool,
    pub since: u64,
    pub highest: Reached,
    pub index_then_paise: Option<i64>,
    pub days_highest: Reached,
    pub again: Result<Again, Untold>,
    pub went: Result<Went, Untold>,
    pub back: Result<Backs, Untold>,
}

pub struct Peaks<'a> {
    known: &'a Known,
    behind: &'a Behind,
    dialled: &'a dyn Dialled,
    cut: Cut,
    chains: Vec<(u64, Prices)>,
}

fn paise(rupees: f64) -> i64 {
    (rupees * PAISE).round() as i64
}

fn lifts(side: Side) -> Way {
    match side {
        Side::Put => Way::Fall,
        Side::Call => Way::Rise,
    }
}

pub(super) fn stand(cut: &Cut, strike: f64) -> Option<Stand> {
    let sigma = cut.at(cut.place(strike)?)?;
    Some(Stand {
        moment: cut.moment,
        gap: cut.forward / cut.moment.index,
        height: cut.height,
        beside: sigma - cut.height,
    })
}

impl<'a> Peaks<'a> {
    pub fn read(
        day: &impl PlayedDay,
        known: &'a Known,
        behind: &'a Behind,
        dialled: &'a dyn Dialled,
    ) -> Self {
        let open = known.hours().open;
        let minutes = (open + MINUTE..=known.second()).step_by(MINUTE as usize);
        let chains = minutes.filter_map(|ends| Some((ends, day.traded(open, ends)?)));
        Self {
            known,
            behind,
            dialled,
            cut: known.cut().level_beyond(),
            chains: chains.collect(),
        }
    }

    pub fn of(&self, legs: &[Contract]) -> Result<Peak, NoPeak> {
        let moved = |leg: &Contract| {
            let way = lifts(leg.side);
            let began = last_fast_move(self.known.index(), self.known.hours(), way)?;
            Some((began, way))
        };
        let last = legs
            .iter()
            .filter_map(moved)
            .max_by_key(|(began, _)| *began);
        let (since, way) = last.ok_or(NoPeak::NoFastMove)?;
        let highest = self.highest(legs, since).ok_or(NoPeak::NotTraded)?;
        let index_then = self.known.index().at(highest.second);
        let (again, went) = match highest.second == self.known.second() {
            true => (Ok(self.level(0.0)), Ok(Went::default())),
            false => (
                self.again(legs, (way, highest), |usual_days| {
                    self.rule((way, highest.second), usual_days)
                }),
                self.went(legs, highest),
            ),
        };
        Ok(Peak {
            way,
            both_sides: legs.iter().any(|leg| lifts(leg.side) != way),
            since,
            highest,
            index_then_paise: index_then.map(paise),
            days_highest: self.highest(legs, 0).unwrap_or(highest),
            again,
            went,
            back: self.back(legs, (highest, index_then)),
        })
    }

    fn since(&self, second: u64) -> &[(u64, Prices)] {
        let from = self.chains.partition_point(|(ends, _)| *ends < second);
        &self.chains[from..]
    }

    fn highest(&self, legs: &[Contract], since: u64) -> Option<Reached> {
        let traded = self.since(since).iter().filter_map(|(second, prices)| {
            let prices = legs.iter().map(|leg| prices.price(leg.side, leg.strike));
            Some(Reached {
                paise: prices.map(|price| price.map(paise)).sum::<Option<i64>>()?,
                second: *second,
            })
        });
        traded.reduce(|best, one| match one.paise > best.paise {
            true => one,
            false => best,
        })
    }

    fn rule(&self, (way, since): (Way, u64), usual_days: f64) -> Option<Rule> {
        let now = self.known.second();
        let minute = (now - self.known.hours().open) / MINUTE;
        let minutes = ((now - since) / MINUTE) as f64;
        let place = (self.behind.group(minute as usize), way);
        let vix = self.known.evening().vix;
        let minutes = minutes.clamp(AT_ONCE, LONGEST);
        rule_after(minutes, self.dialled, place, (vix, usual_days))
    }

    fn price(&self, legs: &[Contract], rule: Rule, to: Moment) -> Result<f64, Untold> {
        let price = |leg: &Contract| predict(&self.cut, rule, to, leg.side, leg.strike);
        let price = legs.iter().map(price).sum::<Option<f64>>();
        price.ok_or(Untold::NoPrice)
    }

    fn level(&self, moved: f64) -> Again {
        let now = self.cut.moment.index;
        let level_paise = paise(now * (1.0 + moved));
        Again {
            level_paise,
            still_paise: level_paise - paise(now),
        }
    }

    fn again(
        &self,
        legs: &[Contract],
        (way, highest): (Way, Reached),
        rule: impl Fn(f64) -> Option<Rule>,
    ) -> Result<Again, Untold> {
        let now = self.cut.moment;
        let sign = if way == Way::Fall { -1.0 } else { 1.0 };
        let reaches = |share: f64| {
            let to = Moment {
                index: now.index * (1.0 + sign * share),
                ..now
            };
            let usual_days = Ahead::new(&self.cut, to).usual_days();
            let rule = rule(usual_days).ok_or(Untold::NoRule)?;
            Ok(self.price(legs, rule, to)? >= highest.paise as f64 / PAISE)
        };
        let mut short = 0.0;
        for at in 0..=TRIES {
            let mut enough = JUDGED_WITHIN * f64::from(at) / f64::from(TRIES);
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
            return Ok(self.level(sign * enough));
        }
        Err(Untold::OutOfReach)
    }

    fn cut_then(&self, second: u64) -> Option<Cut> {
        let (ends, prices) = self.since(second).first()?;
        let moment = self.behind.moment(self.known.index(), *ends)?;
        (*ends == second).then(|| cut(prices, moment).ok())?
    }

    fn by_time(&self, legs: &[Contract], highest: Reached, second: u64) -> Result<i64, Untold> {
        let then = self.cut_then(highest.second).ok_or(Untold::NoSmile)?;
        let then = then.level_beyond();
        let rule = self.steps().time_alone().ok_or(Untold::NoRule)?;
        let (still, to) = (Still::new(&then, rule), self.behind.standing(&then, second));
        let taken = legs.iter().map(|leg| still.takes(to, leg.side, leg.strike));
        let taken = taken.sum::<Option<f64>>().ok_or(Untold::NoPrice)?;
        Ok(paise(taken))
    }

    fn steps(&self) -> Steps<'_> {
        Steps {
            known: self.known,
            behind: self.behind,
            dialled: self.dialled,
        }
    }

    fn back(
        &self,
        legs: &[Contract],
        (highest, index_then): (Reached, Option<f64>),
    ) -> Result<Backs, Untold> {
        let (now, here) = (self.known.second(), self.cut.moment.index);
        let index = index_then.ok_or(Untold::NoIndex)?;
        if (index / here - 1.0).abs() > JUDGED_WITHIN {
            return Err(Untold::OutOfReach);
        }
        let ends = match self.known.day().days_left {
            0 => self.behind.settles(),
            _ => self.known.hours().close,
        };
        if ends <= now {
            return Err(Untold::TooLate);
        }
        let steps = self.steps();
        let worth = |second: u64| {
            if second - now > MEASURED_AHEAD * MINUTE {
                return Err(Untold::NotMeasuredSoFar);
            }
            let each = legs.iter().map(|leg| steps.worth_at(*leg, index, second));
            let price = each.sum::<Option<f64>>().ok_or(Untold::NoPrice)?;
            Ok(Worth {
                paise: shown_paise(price),
                by_time_paise: self.by_time(legs, highest, second),
            })
        };
        let at = |second: u64| BackAt {
            second,
            worth: worth(second),
        };
        let [first, second] = BACK_IN.map(|minutes| now + minutes * MINUTE);
        let before = |second: u64| (second < ends).then(|| at(second));
        Ok([before(first), before(second), Some(at(ends))])
    }

    fn went(&self, legs: &[Contract], highest: Reached) -> Result<Went, Untold> {
        let now = self.cut.moment;
        if matches!(now.settling, Settling::Part { .. }) {
            return Err(Untold::PartOfTheSettlementIsKnown);
        }
        let worth = shown_paise(self.price(legs, Rule::Keeps, now)?);
        let read = |(second, prices): &(u64, Prices)| {
            let moment = self.behind.moment(self.known.index(), *second)?;
            Some((*second, cut(prices, moment).ok()?))
        };
        let cuts: Vec<(u64, Cut)> = self.since(highest.second).iter().filter_map(read).collect();
        let first = cuts.first().filter(|(second, _)| *second == highest.second);
        let (_, first) = first.ok_or(Untold::NoSmile)?;
        let between = cuts.len().saturating_sub(2);
        let mut gone = Shares::default();
        for leg in legs {
            let of = |cut: &Cut| stand(cut, leg.strike);
            let on_the_way = cuts.iter().skip(1).take(between);
            let on_the_way = on_the_way.filter_map(|(_, cut)| of(cut));
            let mut before = of(&first.level_beyond()).ok_or(Untold::NoSmile)?;
            for next in on_the_way.chain(of(&self.cut)) {
                let step = shares(*leg, &before, &next).ok_or(Untold::NoPrice)?;
                gone = gone.plus(step);
                before = next;
            }
        }
        let (index_paise, time_paise) = (paise(gone.index), paise(gone.time));
        Ok(Went {
            index_paise,
            time_paise,
            cooled_paise: worth - highest.paise - index_paise - time_paise,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/peak.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/peak_back.rs"]
mod back_tests;
