use crate::whatif::average::{Moment, Settling};
use crate::whatif::cut::{Cut, NoCut, Prices, cut};
use crate::whatif::days::Day;
use crate::whatif::fades::{Read, UNREAD};
use crate::whatif::judge::Timed;
use crate::whatif::past::{MARK_EVERY, forward_gap, middle, minute_of};
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use time::Date;

const A_MARK: u64 = MARK_EVERY as u64 * MINUTE;
const VIX_IS_STEADY_AFTER: u64 = 15 * MINUTE;
const HOUR: usize = 60;
const HELD_OF_TEN: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotKnown {
    #[error("the day is not the one asked for")]
    AnotherDay,
    #[error("no minute of the session ends there, or no minute is left after it")]
    NoMinute,
    #[error("the index is not known at that minute")]
    NoIndex,
    #[error("India VIX is not known at that minute")]
    NoVix,
    #[error("no option chain is held at that minute")]
    NoChain,
    #[error("no smile can be read at that minute: {0}")]
    NoSmile(&'static str),
    #[error("no rule was made for its year")]
    NoRule,
    #[error("only {0} past days are like it")]
    FewPastDays(usize),
    #[error(
        "no past day like it holds every mark of the run that begins {0} minutes after the open"
    )]
    NoPastRun(usize),
    #[error(
        "{0} minutes of the index are missing, more than a tenth of the day or of its last hour"
    )]
    MinutesMissing(usize),
}

impl NotKnown {
    pub fn name(self) -> &'static str {
        match self {
            Self::AnotherDay => "another_day",
            Self::NoMinute => "no_minute",
            Self::NoIndex => "no_index",
            Self::NoVix => "no_vix",
            Self::NoChain => "no_chain",
            Self::NoSmile(_) => "no_smile",
            Self::NoRule => "no_rule",
            Self::FewPastDays(_) => "few_past_days",
            Self::NoPastRun(_) => "no_past_run",
            Self::MinutesMissing(_) => "minutes_missing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Evening {
    pub index: f64,
    pub vix: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Before<'a> {
    pub day: Day,
    pub timed: &'a Timed,
    pub evening: Evening,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    day: Day,
    hours: Hours,
    second: u64,
    evening: Evening,
    index: Minutes,
    vix: Minutes,
    prices: Prices,
    cut: Cut,
    gap: Option<f64>,
    small: SmallSoFar,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmallSoFar {
    pub marks: Vec<Read>,
    pub now: Read,
}

impl SmallSoFar {
    pub fn of(day: &impl PlayedDay, (timed, index): (&Timed, &Minutes), until: u64) -> Self {
        let open = timed.hours.open;
        let (mut marks, mut gaps, mut now) = (vec![UNREAD], Vec::new(), UNREAD);
        for ends in (open + MINUTE..=until).step_by(MINUTE as usize) {
            let read = day.traded(open, ends).zip(timed.moment(index, ends));
            let is_mark = (ends - open).is_multiple_of(A_MARK);
            if let Some((prices, moment)) = &read {
                if moment.settling == Settling::Whole {
                    gaps.extend(forward_gap(prices, *moment));
                }
                if is_mark || ends == until {
                    let cut = cut(prices, *moment).ok();
                    let bend = cut.as_ref().and_then(|cut| Some(cut.curve? / cut.height));
                    now = [middle(&mut gaps), cut.map(|cut| cut.tilt), bend];
                }
            }
            if is_mark {
                marks.push(if read.is_some() { now } else { UNREAD });
                gaps.clear();
            }
        }
        Self { marks, now }
    }
}

impl Known {
    pub fn at(day: &impl PlayedDay, second: u64, before: Before<'_>) -> Result<Self, NotKnown> {
        let (of, hours) = (before.day, before.timed.hours);
        if (day.date(), day.expiry()) != (of.date, Some(of.expiry)) {
            return Err(NotKnown::AnotherDay);
        }
        let within = hours.open < second && second < hours.close;
        if !within || !(second - hours.open).is_multiple_of(MINUTE) {
            return Err(NotKnown::NoMinute);
        }
        let (mut index, mut vix) = (Vec::new(), Vec::new());
        for ends in (hours.open + MINUTE..=second).step_by(MINUTE as usize) {
            let closes = day.closes(ends);
            index.extend(closes.index.map(|index| (ends, index)));
            vix.extend(closes.vix.map(|vix| (ends, vix)));
        }
        let opened = day.opened(hours.open).map(|index| (hours.open, index));
        let index = Minutes::of_closes(index).opening(opened);
        let vix = Minutes::of_closes(vix);
        index.at(second).ok_or(NotKnown::NoIndex)?;
        let prices = day.traded(hours.open, second).ok_or(NotKnown::NoChain)?;
        let moment = before.timed.moment(&index, second);
        let moment = moment.ok_or(NotKnown::NoIndex)?;
        let cut = cut(&prices, moment).map_err(|reason: NoCut| NotKnown::NoSmile(reason.name()))?;
        let gap = match moment.settling {
            Settling::Whole => Some(forward_gap(&prices, moment).map_err(NotKnown::NoSmile)?),
            Settling::Part { .. } => None,
        };
        let small = SmallSoFar::of(day, (before.timed, &index), second);
        let known = Self {
            day: of,
            hours,
            second,
            evening: before.evening,
            index,
            vix,
            prices,
            cut,
            gap,
            small,
        };
        match known.india_vix() {
            Some(_) => Ok(known),
            None => Err(NotKnown::NoVix),
        }
    }

    pub fn date(&self) -> Date {
        self.day.date
    }

    pub fn day(&self) -> Day {
        self.day
    }

    pub fn hours(&self) -> Hours {
        self.hours
    }

    pub fn second(&self) -> u64 {
        self.second
    }

    pub fn minute(&self) -> u16 {
        minute_of(self.day.date, self.second)
    }

    pub fn evening(&self) -> Evening {
        self.evening
    }

    pub fn index(&self) -> &Minutes {
        &self.index
    }

    pub fn vix(&self) -> &Minutes {
        &self.vix
    }

    pub fn vix_is_steady(&self) -> bool {
        self.second >= self.hours.open + VIX_IS_STEADY_AFTER
    }

    pub fn minutes_missing(&self) -> usize {
        self.missing_since(self.hours.open)
    }

    fn missing_since(&self, from: u64) -> usize {
        let ends = (from + MINUTE..=self.second).step_by(MINUTE as usize);
        ends.filter(|ends| self.index.at(*ends).is_none()).count()
    }

    pub fn held_well_enough(self) -> Result<Self, NotKnown> {
        let so_far = ((self.second - self.hours.open) / MINUTE) as usize;
        let hour = so_far.min(HOUR);
        let lately = self.missing_since(self.second - hour as u64 * MINUTE);
        let missing = self.minutes_missing();
        let is_held = |missing: usize, of: usize| 10 * (of - missing) >= HELD_OF_TEN * of;
        match is_held(missing, so_far) && is_held(lately, hour) {
            true => Ok(self),
            false => Err(NotKnown::MinutesMissing(missing)),
        }
    }

    pub fn india_vix(&self) -> Option<f64> {
        match self.vix_is_steady() {
            true => self.vix.at(self.second),
            false => Some(self.evening.vix),
        }
    }

    pub fn prices(&self) -> &Prices {
        &self.prices
    }

    pub fn moment(&self) -> Moment {
        self.cut.moment
    }

    pub fn cut(&self) -> &Cut {
        &self.cut
    }

    pub fn gap(&self) -> Option<f64> {
        self.gap
    }

    pub fn small(&self) -> &SmallSoFar {
        &self.small
    }

    #[cfg(test)]
    pub(crate) fn priced_as(mut self, prices: Prices) -> Self {
        self.prices = prices;
        self
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/known.rs"]
pub(crate) mod tests;
