use crate::whatif::choose::day_total;
use crate::whatif::days::TradingDays;
use crate::whatif::errors::{DayErrors, Dialled, SIMPLE, day_errors};
use crate::whatif::following::{AN_HOUR, DayMisses, KINDS, NUMBERS, Step, YearFollowed};
use crate::whatif::following::{followed, misses_of};
use crate::whatif::form::{Dial, Key, Shape, Way};
use crate::whatif::judge::Judged;
use crate::whatif::lock::ChainPermit;
use crate::whatif::make::{Ruled, median};
use crate::whatif::marks::{Mark, Scope, marks};
use crate::whatif::measure::{NO_RULE, Read, Setting};
use crate::whatif::redraw::{SEED, share_above_zero};
use crate::whatif::report::{Events, errors as errors_json, marked, reasons};
use crate::whatif::rules::{Alone, Rule};
use crate::whatif::threads::spread;
use crate::whatif::versions::Version;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use time::Date;

const AT_LEAST: f64 = 0.01;
const IN_REDRAWS: f64 = 0.95;
const NAMES: [&str; NUMBERS] = ["drift", "answer_to_a_fall", "answer_to_a_rise"];
const KIND_NAMES: [&str; KINDS] = ["0", "1", "2_or_more"];
const ABOUT: &str = "the rule that stands with three numbers of its own that follow the days: the \
    drift, the answer to a fall and the answer to a rise, for each kind of day. The steps they \
    take are learnt from the volatility at the money 60 minutes after each start, on the days of \
    that kind before; a day's weight halves after halved_after days of its kind, and pull holds \
    the steps back, both chosen for each year from the years before it. Below 60 minutes a step \
    grows in a straight line. It may take the rule's place only if every mark passes and at least \
    1 in 100 less is missed in 95 of 100 redraws";

pub struct Followed<'a> {
    pub rule: &'a dyn Dialled,
    pub step: Step,
}

impl Dialled for Followed<'_> {
    fn shape(&self) -> Shape {
        self.rule.shape()
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        self.rule.alone(key)
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        self.rule.dial(key)
    }

    fn rule(&self, key: Key, minutes: f64, vix: f64, usual_days: f64) -> Option<Rule> {
        let share = (minutes / AN_HOUR).min(1.0);
        let [drift, fall, rise] = self.step.map(|step| share * step);
        let answer = match key.way {
            Way::Fall => fall,
            Way::Rise => rise,
        };
        let rule = self.rule.rule(key, minutes, vix, usual_days)?;
        Some(rule.stepped(drift, answer))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beside {
    pub year: Option<i32>,
    pub days: usize,
    pub standing: f64,
    pub following: f64,
    pub less_in_redraws: Option<f64>,
    pub less_by_1_in_100_in_redraws: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThatFollow {
    pub years: Vec<YearFollowed>,
    pub errors: Vec<DayErrors>,
    pub marks: Vec<Mark>,
    pub beside: Vec<Beside>,
    pub left_out: Vec<(Date, String)>,
}

impl ThatFollow {
    pub fn may_take_its_place(&self) -> bool {
        let over_all = self.beside.first();
        let less = over_all.and_then(|all| all.less_by_1_in_100_in_redraws);
        let passed = !self.marks.is_empty() && self.marks.iter().all(|mark| mark.passed);
        passed && less.is_some_and(|share| share >= IN_REDRAWS)
    }
}

pub fn that_follow<P: ChainPermit>(
    standing: &Version,
    trading: &TradingDays,
    days: &[P],
    setting: &Setting,
    read: impl Fn(&P) -> Read + Sync,
) -> ThatFollow {
    let start_every = standing.numbers.start_every;
    let years: Vec<(i32, Ruled<'_>)> = standing
        .years
        .iter()
        .filter_map(|rule| Some((rule.year, standing.for_year(rule.year)?)))
        .collect();
    let misses = spread(setting.threads, days, |day| {
        let judged = read(day).ok()?;
        let of = years.iter().filter(|(year, _)| *year >= day.date().year());
        let rules: Vec<&dyn Dialled> = of.clone().map(|(_, rule)| rule as &dyn Dialled).collect();
        let misses = misses_of(&judged, start_every, &rules).into_iter();
        let told_by = of.map(|(year, _)| *year);
        Some(told_by.zip(misses).collect::<Vec<(i32, DayMisses)>>())
    });
    let misses: Vec<(i32, DayMisses)> = misses.into_iter().flatten().flatten().collect();
    let followed: Vec<YearFollowed> = years
        .iter()
        .map(|(year, _)| {
            let of = misses.iter().filter(|(told_by, _)| told_by == year);
            followed(
                *year,
                &of.map(|(_, day)| day).collect::<Vec<_>>(),
                trading.dates(),
            )
        })
        .collect();
    let judged: BTreeSet<Date> = standing.errors.iter().map(|day| day.date).collect();
    let tested: Vec<&P> = days
        .iter()
        .filter(|day| judged.contains(&day.date()))
        .collect();
    let errors = spread(setting.threads, &tested, |day| {
        let date = day.date();
        let judged: Judged = read(day).map_err(|reason| (date, reason))?;
        let no_rule = || (date, NO_RULE.to_string());
        let rule = standing.for_year(date.year()).ok_or_else(no_rule)?;
        let of_year = followed.iter().find(|year| year.year == date.year());
        let step = of_year.and_then(|year| year.steps.get(&date));
        let (_, step) = *step.ok_or_else(no_rule)?;
        let rule = Followed { rule: &rule, step };
        Ok(day_errors(&judged, start_every, &[&rule]))
    });
    let (errors, left_out): (Vec<_>, Vec<_>) = errors.into_iter().partition(Result::is_ok);
    let errors: Vec<DayErrors> = errors.into_iter().flatten().collect();
    let redraws = standing.numbers.redraws;
    ThatFollow {
        years: followed,
        marks: match standing.marks.is_empty() {
            true => Vec::new(),
            false => marks(&errors, SIMPLE, (Scope::FreeDays, &setting.limits), redraws),
        },
        beside: beside(standing, &errors, redraws),
        errors,
        left_out: left_out.into_iter().filter_map(Result::err).collect(),
    }
}

fn beside(standing: &Version, following: &[DayErrors], redraws: usize) -> Vec<Beside> {
    let pairs: Vec<(i32, f64, f64)> = standing
        .totals()
        .into_iter()
        .filter_map(|(date, standing)| {
            let followed = following.binary_search_by_key(&date, |day| day.date).ok()?;
            let followed = day_total(&following[followed])?[SIMPLE];
            Some((date.year(), standing, followed))
        })
        .collect();
    let of = |asked: Option<i32>| {
        let held = pairs.iter();
        let held = held.filter(|(year, ..)| asked.is_none_or(|asked| *year == asked));
        let seed = SEED ^ asked.map_or(0, |year| year as u64);
        let less_by = |at_least: f64| {
            let gains = held.clone().map(|(_, a, b)| (1.0 - at_least) * a - b);
            share_above_zero(&gains.collect::<Vec<f64>>(), redraws, seed)
        };
        Beside {
            year: asked,
            days: held.clone().count(),
            standing: held.clone().map(|(_, a, _)| a).sum(),
            following: held.clone().map(|(.., b)| b).sum(),
            less_in_redraws: less_by(0.0),
            less_by_1_in_100_in_redraws: less_by(AT_LEAST),
        }
    };
    let years: BTreeSet<i32> = pairs.iter().map(|(year, ..)| *year).collect();
    let every = (!pairs.is_empty()).then_some(None);
    let every = every.into_iter().chain(years.into_iter().map(Some));
    every.map(of).collect()
}

pub fn that_follow_json(found: &ThatFollow, events: &Events) -> Value {
    json!({
        "about": ABOUT,
        "may_take_the_rule_s_place": found.may_take_its_place(),
        "years": found.years.iter().map(year_json).collect::<Vec<Value>>(),
        "marks": marked(&found.marks),
        "beside_the_rule": found.beside.iter().map(beside_json).collect::<Vec<Value>>(),
        "errors": errors_json(&found.errors, &["that_follows"], events),
        "left_out": reasons(&found.left_out),
    })
}

fn beside_json(beside: &Beside) -> Value {
    json!({
        "year": beside.year,
        "days": beside.days,
        "the_rule": beside.standing,
        "that_follows": beside.following,
        "less": (beside.standing > 0.0).then(|| 1.0 - beside.following / beside.standing),
        "less_in_redraws": beside.less_in_redraws,
        "less_by_1_in_100_in_redraws": beside.less_by_1_in_100_in_redraws,
    })
}

fn year_json(year: &YearFollowed) -> Value {
    json!({
        "year": year.year,
        "days_before": year.days_before,
        "halved_after": year.follows.map(|follows| follows.halved_after),
        "pull": year.follows.map(|follows| follows.pull),
        "missed_at_the_money_without": year.missed_without,
        "missed_at_the_money_with": year.missed_with,
        "starts_not_read": year.starts_not_read,
        "steps": (0..KINDS).map(|kind| steps_json(year, kind)).collect::<Vec<Value>>(),
    })
}

fn steps_json(year: &YearFollowed, kind: usize) -> Value {
    let held = year.steps.values().filter(|(of, _)| *of == kind);
    let moved = |number: usize| {
        let sizes = held.clone().map(|(_, step)| step[number].abs());
        let largest = sizes.clone().reduce(f64::max);
        json!({ "middle": median(sizes.collect()), "largest": largest })
    };
    let each = NAMES.iter().enumerate();
    let mut row: Map<String, Value> = each
        .map(|(number, name)| (name.to_string(), moved(number)))
        .collect();
    row.insert("days_left".to_string(), json!(KIND_NAMES[kind]));
    row.insert("days".to_string(), json!(held.count()));
    Value::Object(row)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/followed.rs"]
mod tests;
