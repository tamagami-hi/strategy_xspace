use crate::whatif::behind::{Behind, Form};
use crate::whatif::errors::Dialled;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::measure::NO_RULE;
use crate::whatif::mover::Mover;
use crate::whatif::one_day::{Around, OneDay};
use crate::whatif::past_table::PastTable;
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::planned::Planned;
use crate::whatif::played::PlayedDay;
use crate::whatif::real_way::RealWay;
use crate::whatif::rule::ChosenRule;
use crate::whatif::spot::MINUTE;
use time::Date;

pub const DECIDES: usize = 30;
pub const DECIDES_AT: u16 = 9 * 60 + 45;
pub const BEFORE_THE_FIRST: [usize; 5] = [5, 10, 15, 20, 25];
const EVERY: usize = 30;
const HALVES_A_DAY: usize = 12;
const HUNDREDTHS: f64 = 100.0;

const fn every_day(run: usize, like: bool) -> Form {
    Form {
        every_day: true,
        like,
        ..Form::plain(run)
    }
}

pub const PLAIN: Form = Form::plain(60);
pub const EVERY_DAY: Form = every_day(60, false);
pub const WHOLE: Form = Form {
    whole: true,
    ..every_day(120, false)
};
pub const LIKE: Form = every_day(120, true);
pub const LIKE_AN_HOUR: Form = every_day(60, true);
pub const VARIANTS: [Form; 5] = [PLAIN, EVERY_DAY, WHOLE, LIKE, LIKE_AN_HOUR];
pub const WITH_A_LIKE_SMILE: [Form; 2] =
    [with_a_like_smile(WHOLE), with_a_like_smile(LIKE_AN_HOUR)];
pub const BY_ITS_OWN_CLOCK: [Form; 4] = [
    by_its_own_clock(WHOLE),
    by_its_own_clock(LIKE_AN_HOUR),
    by_its_own_clock(WITH_A_LIKE_SMILE[0]),
    by_its_own_clock(WITH_A_LIKE_SMILE[1]),
];
pub const WITH_A_LIKE_MORNING: Form = Form {
    like_morning: true,
    ..WHOLE
};
const A_LIKE_MORNING: &str = "_with_a_like_morning";
const A_LIKE_SMILE: &str = "_with_a_like_smile";
const OWN_CLOCK: &str = "_by_its_own_clock";

const fn with_a_like_smile(form: Form) -> Form {
    Form {
        like_smile: true,
        ..form
    }
}

const fn by_its_own_clock(form: Form) -> Form {
    Form {
        own_clock: true,
        ..form
    }
}

pub fn form_named(name: &str) -> Option<Form> {
    let every = VARIANTS.into_iter().chain(WITH_A_LIKE_SMILE);
    let every = every.chain(BY_ITS_OWN_CLOCK);
    let every = every.chain([WITH_A_LIKE_MORNING]);
    every.into_iter().find(|form| form_name(*form) == name)
}

pub fn form_name(form: Form) -> String {
    let named = |is: bool, name| if is { name } else { "" };
    let smile = named(form.like_smile, A_LIKE_SMILE);
    let morning = named(form.like_morning, A_LIKE_MORNING);
    let clock = named(form.own_clock, OWN_CLOCK);
    let how = match form {
        Form { like: true, .. } => "like",
        Form { whole: true, .. } => return format!("whole_day{morning}{smile}{clock}"),
        Form {
            every_day: true, ..
        } => "every_day",
        Form {
            remembers: true, ..
        } => "remembers",
        Form { one_size: true, .. } => "keeps_one_size",
        _ => "plain",
    };
    format!("{how}_{}{morning}{smile}{clock}", form.run)
}

pub fn every_start() -> Vec<usize> {
    (1..=HALVES_A_DAY).map(|half| half * EVERY).collect()
}

#[derive(Clone, Copy)]
pub struct Judging<'a> {
    pub around: Around<'a>,
    pub rule: &'a ChosenRule,
    pub dice: Dice,
    pub planned: &'a Planned,
    pub movers: &'a [Mover],
}

pub struct Start<'a, D> {
    pub day: &'a D,
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub paths: &'a Paths,
    pub way: &'a RealWay,
    pub dialled: &'a dyn Dialled,
    pub limits: Option<[f64; 2]>,
    pub read: &'a OneDay<'a, D>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answered<R> {
    pub date: Date,
    pub form: Form,
    pub start: usize,
    pub found: Result<R, String>,
}

pub fn vix_limits(table: &PastTable, before: Date, least: usize) -> Option<[f64; 2]> {
    let days = table.days_before(before);
    let mut then: Vec<f64> = days.filter_map(|day| day.vix_x100(DECIDES_AT)).collect();
    then.sort_by(f64::total_cmp);
    let count = then.len();
    (count >= least.max(1)).then(|| [then[count / 3], then[2 * count / 3]])
}

impl<D> Start<'_, D> {
    pub fn third(&self) -> Option<usize> {
        third_of(self.limits, HUNDREDTHS * self.known.india_vix()?)
    }
}

fn third_of(limits: Option<[f64; 2]>, vix_x100: f64) -> Option<usize> {
    let limits = limits?.into_iter();
    Some(limits.filter(|limit| vix_x100 >= *limit).count())
}

pub(super) fn dice_of(dice: Dice, date: Date) -> Dice {
    let day = u64::from(date.to_julian_day().unsigned_abs());
    Dice {
        seed: dice.seed ^ (day << 32),
        ..dice
    }
}

impl Judging<'_> {
    pub fn on<D: PlayedDay, R>(
        &self,
        day: &D,
        asked: (&[Form], &[usize]),
        ask: impl FnMut(&Start<'_, D>) -> R,
    ) -> Vec<Answered<R>> {
        let date = day.date();
        let read = OneDay::of(day, self.around);
        let rule = self.rule.for_day(date).ok_or_else(|| NO_RULE.to_string());
        let why = match (read, rule) {
            (Ok(read), Ok(rule)) => return drawn(&read, (&rule, self.dice), asked, ask),
            (Err(why), _) | (_, Err(why)) => why,
        };
        let (forms, starts) = asked;
        let each = forms
            .iter()
            .flat_map(|form| starts.iter().map(move |start| (form, start)));
        each.map(|(form, start)| Answered {
            date,
            form: *form,
            start: *start,
            found: Err(why.clone()),
        })
        .collect()
    }
}

type KnownThen = Result<(Known, RealWay), NotKnown>;

pub fn drawn<D: PlayedDay, R>(
    read: &OneDay<'_, D>,
    (dialled, dice): (&dyn Dialled, Dice),
    (forms, starts): (&[Form], &[usize]),
    mut ask: impl FnMut(&Start<'_, D>) -> R,
) -> Vec<Answered<R>> {
    let (hours, date) = (read.timed().hours, read.day().date());
    let second = |start: usize| hours.open + start as u64 * MINUTE;
    let starts = starts.iter().copied();
    let known: Vec<(usize, KnownThen)> = starts
        .filter(|start| second(*start) < hours.close)
        .map(|start| {
            let known = read.known(second(start));
            let known = known.map(|known| {
                let way = RealWay::of(&known, read.day());
                (known, way)
            });
            (start, known)
        })
        .collect();
    let dice = dice_of(dice, date);
    let limits = vix_limits(read.table(), date, dice.least_past_days);
    let mut answered = Vec::with_capacity(forms.len() * known.len());
    for form in forms {
        let behind = read.behind(*form);
        for (start, known) in &known {
            let mut found = || {
                let (known, way) = known.as_ref().map_err(|why| *why)?;
                let behind = behind.as_ref().map_err(|why| *why)?;
                let paths = paths(known, behind, dialled, dice)?;
                Ok(ask(&Start {
                    day: read.day(),
                    known,
                    behind,
                    paths: &paths,
                    way,
                    dialled,
                    limits,
                    read,
                }))
            };
            let found: Result<R, NotKnown> = found();
            answered.push(Answered {
                date,
                form: *form,
                start: *start,
                found: found.map_err(|why| why.name().to_string()),
            });
        }
    }
    answered
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/judging.rs"]
pub(crate) mod tests;
