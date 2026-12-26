use crate::whatif::bends_beside::{DayBeside, beside, judged_beside};
use crate::whatif::bends_in_time::{InTime, Judged as Answer, in_time_by};
use crate::whatif::day_parts::{DayParts, day_parts};
use crate::whatif::days::{Day, Index};
use crate::whatif::decay::{DecayOfDay, decay_of};
use crate::whatif::errors::{DayErrors, MOVES, SIMPLE, day_errors};
use crate::whatif::growth::Growth;
use crate::whatif::judge::Judged;
use crate::whatif::limits::Limits;
use crate::whatif::marks::{Mark, Scope, marks};
use crate::whatif::measure::NO_RULE;
use crate::whatif::rule::{ChosenRule, InYear};
use time::Date;
use time::macros::date;

pub const NO_USUAL_SMILE: &str = "no_usual_smile_for_its_year";
const BANKNIFTY_JUDGES: [Date; 2] = [date!(2019 - 01 - 18), date!(2023 - 12 - 31)];
const FINNIFTY_JUDGES: [Date; 2] = [date!(2022 - 10 - 19), date!(2023 - 12 - 31)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaidOn {
    Banknifty,
    Finnifty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    Before,
    Judging,
    After,
}

impl LaidOn {
    pub const ALL: [Self; 2] = [Self::Banknifty, Self::Finnifty];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|on| on.index().name() == name)
    }

    pub fn index(self) -> Index {
        match self {
            Self::Banknifty => Index::Banknifty,
            Self::Finnifty => Index::Finnifty,
        }
    }

    pub fn judges_between(self) -> [Date; 2] {
        match self {
            Self::Banknifty => BANKNIFTY_JUDGES,
            Self::Finnifty => FINNIFTY_JUDGES,
        }
    }

    pub fn when(self, date: Date) -> When {
        let [first, last] = self.judges_between();
        match (date < first, date > last) {
            (true, _) => When::Before,
            (_, true) => When::After,
            _ => When::Judging,
        }
    }

    pub fn can_say(self) -> &'static str {
        match self {
            Self::Banknifty => "it_can_stop_the_new_rule_and_not_prove_it",
            Self::Finnifty => "it_judges_the_new_rule",
        }
    }

    pub fn says(self, answer: Answer) -> &'static str {
        match (self, answer) {
            (Self::Banknifty, Answer::Passed) => "not_stopped",
            (Self::Banknifty, Answer::Failed) => "stopped",
            _ => answer.name(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotOneMaking {
    #[error("a rule was made on {0}, and only NIFTY's numbers are laid on another index")]
    MadeElsewhere(String),
    #[error("today's rule bends already: --rule names the one without the usual smile")]
    TodayBends,
    #[error("the new rule holds no usual smile: --new-rule names the one that bends")]
    NewDoesNotBend,
    #[error("the two rules have not the same form, so more than the usual smile is between them")]
    OtherForm,
    #[error("the two rules were not made from the same files of the same days")]
    OtherDays,
}

#[derive(Debug, Clone, Copy)]
pub struct Rules<'a> {
    today: &'a ChosenRule,
    new: &'a ChosenRule,
}

impl<'a> Rules<'a> {
    pub fn of(today: &'a ChosenRule, new: &'a ChosenRule) -> Result<Self, NotOneMaking> {
        let mut elsewhere = [today, new]
            .into_iter()
            .filter(|rule| rule.made_on != Index::Nifty.name());
        if let Some(rule) = elsewhere.next() {
            return Err(NotOneMaking::MadeElsewhere(rule.made_on.clone()));
        }
        match (&today.bends_sha256, &new.bends_sha256) {
            (Some(_), _) => Err(NotOneMaking::TodayBends),
            (_, None) => Err(NotOneMaking::NewDoesNotBend),
            _ if today.form != new.form => Err(NotOneMaking::OtherForm),
            _ if today.inputs != new.inputs => Err(NotOneMaking::OtherDays),
            _ => Ok(Self { today, new }),
        }
    }

    pub fn of_its_year(&self, day: &Day) -> Result<([InYear<'a>; 2], Growth), &'static str> {
        let year = day.date.year();
        let held = self.today.for_year(year).zip(self.new.for_year(year));
        let (today, new) = held.ok_or(NO_RULE)?;
        let growth = self.new.growth(year, day.days_left);
        Ok(([today, new], growth.ok_or(NO_USUAL_SMILE)?))
    }

    pub fn laid(
        &self,
        judged: &Judged,
        nifty_expires: Option<Date>,
        start_every: u64,
    ) -> Result<LaidDay, &'static str> {
        let ([today, new], growth) = self.of_its_year(&judged.day)?;
        Ok(LaidDay {
            day: judged.day,
            nifty_expires,
            in_time: decay_of(judged, |_, _| None, Some(growth)),
            beside: beside(judged, start_every, [&today, &new]),
            errors: day_errors(judged, start_every, &[&today, &new]),
            parts: day_parts(judged, start_every, [&today, &new]),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaidDay {
    pub day: Day,
    pub nifty_expires: Option<Date>,
    pub in_time: DecayOfDay,
    pub beside: DayBeside,
    pub errors: DayErrors,
    pub parts: DayParts,
}

impl LaidDay {
    pub fn has_its_own_expiry(&self) -> bool {
        self.nifty_expires
            .is_some_and(|expiry| expiry != self.day.expiry)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub days: Vec<(Day, Option<Date>)>,
    pub in_time: Vec<DecayOfDay>,
    pub beside: Vec<DayBeside>,
    pub errors: Vec<DayErrors>,
    pub parts: Vec<DayParts>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditions {
    pub time_alone: Answer,
    pub single_predictions: Answer,
    pub no_mark_lost: Answer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub in_time: InTime,
    pub today: Vec<Mark>,
    pub new: Vec<Mark>,
    pub conditions: Conditions,
}

impl Conditions {
    pub fn answer(&self) -> Answer {
        let every = [self.time_alone, self.single_predictions, self.no_mark_lost];
        match (
            every.contains(&Answer::Failed),
            every.contains(&Answer::NotRead),
        ) {
            (true, _) => Answer::Failed,
            (_, true) => Answer::NotRead,
            _ => Answer::Passed,
        }
    }
}

pub fn lost(today: &[Mark], new: &[Mark]) -> Vec<&'static str> {
    let both = today.iter().zip(new);
    let lost = both.filter(|(today, new)| today.passed && !new.passed);
    lost.map(|(today, _)| today.name).collect()
}

impl Block {
    pub fn of<'d>(days: impl Iterator<Item = &'d LaidDay>) -> Self {
        let mut block = Self::default();
        for day in days {
            block.days.push((day.day, day.nifty_expires));
            block.in_time.push(day.in_time.clone());
            block.beside.push(day.beside.clone());
            block.errors.push(day.errors.clone());
            block.parts.push(day.parts.clone());
        }
        block
    }

    pub fn read(&self, limits: &Limits, redraws: usize) -> Found {
        let in_time = in_time_by(MOVES, &self.in_time, redraws);
        let of = |rule| marks(&self.errors, rule, (Scope::FreeDays, limits), redraws);
        let (today, new) = (of(SIMPLE), of(SIMPLE + 1));
        let no_mark_lost = match (self.errors.is_empty(), lost(&today, &new).is_empty()) {
            (true, _) => Answer::NotRead,
            (_, true) => Answer::Passed,
            _ => Answer::Failed,
        };
        Found {
            conditions: Conditions {
                time_alone: in_time.judged(),
                single_predictions: judged_beside(&self.beside, redraws),
                no_mark_lost,
            },
            in_time,
            today,
            new,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/laid.rs"]
pub(crate) mod tests;
