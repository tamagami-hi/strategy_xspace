use crate::whatif::errors::DayErrors;
use crate::whatif::limits::Limits;
use crate::whatif::marks::{Judge, Mark, Paid, Point, Scope, Sold, better, left_out, off, worse};
use crate::whatif::redraw::{SEED, drawn};
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub marks: Vec<Mark>,
    pub a_right_rule_holds_them: Option<f64>,
}

pub fn marks_told(
    days: &[DayErrors],
    rule: usize,
    limits: &Limits,
    (redraws, seed): (usize, u64),
) -> Told {
    let judge = Judge {
        days,
        rule,
        scope: Scope::FreeDays,
        redraws,
        limits,
        near: false,
    };
    Told {
        marks: judge.marks(),
        a_right_rule_holds_them: Right::of(&judge).holds(days, (redraws, SEED ^ seed)),
    }
}

struct Fair {
    days: Vec<Sold>,
    needed: f64,
    far: bool,
}

struct Right<'a> {
    compared: Vec<Vec<Point>>,
    paid: Vec<Fair>,
    limits: &'a Limits,
}

fn as_good(mut points: Vec<Point>) -> Option<Vec<Point>> {
    let rule = points.iter().map(|point| point.rule).sum::<f64>();
    let share = better(&points) / rule;
    points.iter_mut().for_each(|point| point.rule *= share);
    share.is_finite().then_some(points)
}

fn nothing_missed(mut days: Vec<Sold>) -> Option<Vec<Sold>> {
    let missed = off(&days)?;
    days.iter_mut().for_each(|day| day.off -= missed * day.by);
    Some(days)
}

impl<'a> Right<'a> {
    fn of(judge: &Judge<'a>) -> Self {
        let compared = judge.compared().into_iter().filter(|held| held.judges);
        let near = judge.near_paid().into_iter().map(|paid| (paid, false));
        let far = judge.far_paid().into_iter().map(|paid| (paid, true));
        let paid = near.chain(far).filter(|(paid, _)| paid.judges);
        let fair = |(paid, far): (Paid, bool)| {
            Some(Fair {
                needed: paid.needed,
                days: nothing_missed(paid.days)?,
                far,
            })
        };
        Self {
            compared: compared.filter_map(|held| as_good(held.points)).collect(),
            paid: paid.filter_map(fair).collect(),
            limits: judge.limits,
        }
    }

    fn holds(&self, days: &[DayErrors], (redraws, seed): (usize, u64)) -> Option<f64> {
        if self.compared.is_empty() || self.paid.is_empty() || redraws == 0 {
            return None;
        }
        let places = days.iter().enumerate();
        let places: BTreeMap<Date, usize> = places.map(|(at, day)| (day.date, at)).collect();
        let mut held = 0_usize;
        drawn(days.len(), redraws, seed, |counts| {
            held += usize::from(self.holds_on(|date| counts[places[&date]] as usize));
        });
        Some(held as f64 / redraws as f64)
    }

    fn holds_on(&self, times: impl Fn(Date) -> usize) -> bool {
        let is_no_worse = |points: &Vec<Point>| {
            let again = points.iter();
            let again = again.flat_map(|point| std::iter::repeat_n(*point, times(point.date)));
            let again: Vec<Point> = again.collect();
            worse(&again).is_none_or(|worse| worse <= self.limits.worse_by)
        };
        let is_fair = |fair: &Fair| {
            let again = fair.days.iter();
            let again = again.flat_map(|day| std::iter::repeat_n(*day, times(day.date)));
            let again: Vec<Sold> = again.collect();
            let within =
                |days: &[Sold], needed: f64| off(days).is_none_or(|off| off.abs() <= needed);
            let needed = self.limits.far_options_without;
            within(&again, fair.needed)
                && (!fair.far
                    || left_out(&again, self.limits)
                        .iter()
                        .all(|days| within(days, needed)))
        };
        self.compared.iter().all(is_no_worse) && self.paid.iter().all(is_fair)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/right_rule.rs"]
mod tests;
