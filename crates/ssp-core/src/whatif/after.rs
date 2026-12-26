use crate::archive::chain::columns::Side;
use crate::whatif::average::Moment;
use crate::whatif::between::rule_after;
use crate::whatif::cells::priced;
use crate::whatif::cut::Cut;
use crate::whatif::errors::{Dialled, FAR_FROM, NO_DIAL, Priced};
use crate::whatif::fast::{FAST, FastMove, fast_move, largest_within_an_hour};
use crate::whatif::form::{Group, Way};
use crate::whatif::judge::{Contract, JUDGED_WITHIN, Judged, Missed, OUTSIDE};
use crate::whatif::own::left_over;
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::MINUTE;
use std::collections::BTreeMap;
use time::Date;

pub const LATER: [u64; 3] = [30, 60, 120];
pub const JUDGED_LATER: [u64; 2] = [30, 60];
const BACK_AFTER: u64 = 15 * MINUTE;
const BACK_WITHIN: f64 = 0.0005;
const SIDES: [Side; 2] = [Side::Put, Side::Call];
const PAST_THE_CLOSE: &str = "the_day_ends_before";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Since {
    Furthest,
    FirstFast,
}

impl Since {
    pub const ALL: [Self; 2] = [Self::Furthest, Self::FirstFast];

    pub fn name(self) -> &'static str {
        match self {
            Self::Furthest => "furthest_point",
            Self::FirstFast => "first_fast_minute",
        }
    }

    fn of(self, found: &FastMove) -> u64 {
        match self {
            Self::Furthest => found.furthest,
            Self::FirstFast => found.first_fast,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Options {
    NearPuts,
    NearCalls,
    FarPuts,
    FarCalls,
}

impl Options {
    pub const ALL: [Self; 4] = [
        Self::NearPuts,
        Self::NearCalls,
        Self::FarPuts,
        Self::FarCalls,
    ];

    fn of(side: Side, away: f64) -> Option<Self> {
        let out = match side {
            Side::Put => -away,
            Side::Call => away,
        };
        match (away.abs() <= FAR_FROM, side) {
            (true, Side::Put) => Some(Self::NearPuts),
            (true, Side::Call) => Some(Self::NearCalls),
            (false, _) if !(FAR_FROM..=JUDGED_WITHIN).contains(&out) => None,
            (false, Side::Put) => Some(Self::FarPuts),
            (false, Side::Call) => Some(Self::FarCalls),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::NearPuts => "near_puts",
            Self::NearCalls => "near_calls",
            Self::FarPuts => "far_puts",
            Self::FarCalls => "far_calls",
        }
    }

    pub fn are_near(self) -> bool {
        matches!(self, Self::NearPuts | Self::NearCalls)
    }

    pub fn follow(self, way: Way) -> bool {
        match self {
            Self::NearPuts | Self::FarPuts => way == Way::Fall,
            Self::NearCalls | Self::FarCalls => way == Way::Rise,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Later {
    pub since: Since,
    pub minutes: u64,
    pub movement: f64,
    pub left_over: Option<f64>,
    pub options: BTreeMap<Options, Priced>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Back {
    pub minutes: u64,
    pub left_over: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AfterMove {
    pub way: Way,
    pub found: FastMove,
    pub movement: f64,
    pub usual_days: Option<f64>,
    pub gained: Option<f64>,
    pub later: Vec<Later>,
    pub back: Option<Back>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AfterDay {
    pub date: Date,
    pub days_left: usize,
    pub moves: Vec<AfterMove>,
    pub too_late: Vec<Way>,
    pub missed: Missed,
}

pub fn after_day(day: &Judged, dialled: &dyn Dialled) -> AfterDay {
    let mut found = AfterDay {
        date: day.day.date,
        days_left: day.day.days_left,
        moves: Vec::new(),
        too_late: Vec::new(),
        missed: day.unread.clone(),
    };
    for way in Way::ALL {
        match fast_move(&day.minutes, day.hours, way) {
            Some(fast) => {
                let after = after_move(day, dialled, (way, fast), &mut found.missed);
                found.moves.push(after);
            }
            None if largest_within_an_hour(&day.minutes, day.hours, way) >= FAST => {
                found.too_late.push(way)
            }
            None => {}
        }
    }
    found
}

fn after_move(
    day: &Judged,
    dialled: &dyn Dialled,
    (way, found): (Way, FastMove),
    missed: &mut Missed,
) -> AfterMove {
    let mut miss = |reason: String| *missed.entry(reason).or_default() += 1;
    let level = |second| day.minutes.at(second).unwrap_or(f64::NAN);
    let (mut usual_days, mut gained) = (None, None);
    match (day.cut(found.began), day.cut(found.furthest)) {
        (Ok(then), Ok(now)) => {
            usual_days = Some(Ahead::new(&then, now.moment).usual_days());
            gained = Some((now.height / then.height).ln());
        }
        (Err(reason), _) => miss(format!("began_{reason}")),
        (_, Err(reason)) => miss(format!("furthest_{reason}")),
    }
    let mut later = Vec::new();
    for since in Since::ALL {
        for minutes in LATER {
            match Ruled::at(day, dialled, since.of(&found), minutes) {
                Ok(ruled) => later.push(Later {
                    since,
                    minutes,
                    movement: ruled.ahead().movement(),
                    left_over: ruled.left_over(day),
                    options: ruled.options(day, &mut miss),
                }),
                Err(reason) => miss(format!("{}_{reason}", since.name())),
            }
        }
    }
    AfterMove {
        way,
        found,
        movement: (level(found.furthest) / level(found.began)).ln(),
        usual_days,
        gained,
        later,
        back: back(day, dialled, (way, found.furthest)),
    }
}

fn back(day: &Judged, dialled: &dyn Dialled, (way, furthest): (Way, u64)) -> Option<Back> {
    let level = day.minutes.at(furthest)?;
    let again = |(_, price): &(u64, f64)| way.gone(level, *price) >= -BACK_WITHIN;
    let from = furthest + BACK_AFTER - 1;
    let (second, _) = day.minutes.within(from, day.hours.close).find(again)?;
    let minutes = (second - furthest) / MINUTE;
    let ruled = Ruled::at(day, dialled, furthest, minutes).ok();
    Some(Back {
        minutes,
        left_over: ruled.and_then(|ruled| ruled.left_over(day)),
    })
}

struct Ruled {
    cut: Cut,
    to: Moment,
    start: u64,
    end: u64,
    rule: Rule,
}

impl Ruled {
    fn at(day: &Judged, dialled: &dyn Dialled, start: u64, minutes: u64) -> Result<Self, String> {
        let end = start + minutes * MINUTE;
        if end > day.hours.close {
            return Err(PAST_THE_CLOSE.to_string());
        }
        let cut = day.cut(start).map_err(|reason| format!("start_{reason}"))?;
        let to = day.moment(end).ok_or("end_no_index")?;
        let ahead = Ahead::new(&cut, to);
        if ahead.is_settled() {
            return Err("end_settled".to_string());
        }
        let place = (
            Group::of(&day.day, day.clock().settles(), start),
            Way::of(cut.moment.index, to.index),
        );
        let known = (day.vix, ahead.usual_days());
        let rule = rule_after(minutes as f64, dialled, place, known).ok_or(NO_DIAL)?;
        Ok(Self {
            cut,
            to,
            start,
            end,
            rule,
        })
    }

    fn ahead(&self) -> Ahead<'_> {
        Ahead::new(&self.cut, self.to)
    }

    fn left_over(&self, day: &Judged) -> Option<f64> {
        let now = day.cut(self.end).ok()?;
        left_over(&self.ahead(), &now, self.rule).map(|left| left.height)
    }

    fn options(&self, day: &Judged, miss: &mut impl FnMut(String)) -> BTreeMap<Options, Priced> {
        let mut sums = BTreeMap::new();
        let prices = day.prices(self.start).zip(day.prices(self.end));
        let Some((then, now)) = prices else {
            miss("end_no_frame".to_string());
            return sums;
        };
        let ahead = self.ahead();
        let forward = self.cut.settles_at();
        for strike in then.strikes.iter().copied() {
            let away = strike / forward - 1.0;
            for side in SIDES {
                let traded = then.price(side, strike);
                let Some(options) = traded.and_then(|_| Options::of(side, away)) else {
                    continue;
                };
                let Some(real) = now.price(side, strike) else {
                    miss("contract_not_traded_at_the_end".to_string());
                    continue;
                };
                let contract = ahead.reads(strike).map(|reads| Contract {
                    side,
                    strike,
                    distance: away.abs(),
                    reads,
                    premiums: ahead.premiums(side, strike),
                    real,
                });
                let price = contract.map(|contract| priced(&contract, self.rule));
                match (contract, price.filter(|price| price.is_finite())) {
                    (Some(contract), Some(price)) => {
                        let settles_at = ahead.strike_at(0.0);
                        let sum: &mut Priced = sums.entry(options).or_default();
                        sum.add(&contract, settles_at, &[price]);
                    }
                    _ => miss(OUTSIDE.to_string()),
                }
            }
        }
        sums
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/after.rs"]
pub(crate) mod tests;
