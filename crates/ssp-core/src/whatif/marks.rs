use crate::whatif::check::Check;
use crate::whatif::errors::{DayErrors, Distance, Fast, Hour, KEEPS, MOVES, Priced, Row};
use crate::whatif::form::{After, Group, Way};
use crate::whatif::limits::Limits;
use crate::whatif::redraw::{SEED, drawn, middle_90};
use serde::Serialize;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    FreeDays,
    Year2024,
    Sensex,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub name: &'static str,
    pub asks: &'static str,
    pub passed: bool,
    pub checks: Vec<Check>,
}

pub fn marks(
    days: &[DayErrors],
    rule: usize,
    (scope, limits): (Scope, &Limits),
    redraws: usize,
) -> Vec<Mark> {
    let judge = Judge {
        days,
        rule,
        scope,
        redraws,
        limits,
        near: true,
    };
    judge.marks()
}

fn all_that_judge(checks: &[Check]) -> bool {
    let mut judging = checks.iter().filter(|check| check.judges).peekable();
    judging.peek().is_some() && judging.all(|check| check.passed)
}

type Side = Option<Way>;
const SIDES: [Side; 3] = [Some(Way::Fall), Some(Way::Rise), None];

fn named(side: Side) -> &'static str {
    side.map_or("both", Way::name)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Point {
    pub(super) date: Date,
    pub(super) simple: [f64; 2],
    pub(super) rule: f64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Sold {
    pub(super) date: Date,
    pub(super) off: f64,
    pub(super) by: f64,
}

pub(super) fn off(days: &[Sold]) -> Option<f64> {
    let (off, by) = days
        .iter()
        .fold((0.0, 0.0), |(off, by), day| (off + day.off, by + day.by));
    (by > 0.0).then(|| off / by)
}

pub(super) fn better(points: &[Point]) -> f64 {
    [MOVES, KEEPS]
        .map(|simple| points.iter().map(|point| point.simple[simple]).sum::<f64>())
        .into_iter()
        .fold(f64::MAX, f64::min)
}

pub(super) fn worse(points: &[Point]) -> Option<f64> {
    let better = better(points);
    let rule = points.iter().map(|point| point.rule).sum::<f64>();
    match (points.is_empty(), better > 0.0) {
        (true, _) => None,
        (false, true) => Some(rule / better - 1.0),
        (false, false) => (rule <= 0.0).then_some(0.0),
    }
}

pub(super) fn left_out(days: &[Sold], limits: &Limits) -> [Vec<Sold>; 2] {
    let other_years = days.iter();
    let other_years = other_years.filter(|day| day.date.year() != limits.year_left_out);
    let left_out = limits.best_days_left_out.min(days.len());
    let mut lowest_gone = days.to_vec();
    lowest_gone.sort_by(|a, b| a.off.total_cmp(&b.off));
    let highest_gone = lowest_gone[..days.len() - left_out].to_vec();
    lowest_gone.drain(..left_out);
    let size = |held: &[Sold]| off(held).map_or(0.0, f64::abs);
    let others = match size(&highest_gone) > size(&lowest_gone) {
        true => highest_gone,
        false => lowest_gone,
    };
    [other_years.copied().collect(), others]
}

pub(super) struct Compared {
    after: After,
    on: &'static str,
    side: Side,
    pub(super) points: Vec<Point>,
    pub(super) judges: bool,
}

pub(super) struct Paid {
    after: After,
    on: &'static str,
    way: Way,
    pub(super) days: Vec<Sold>,
    pub(super) needed: f64,
    pub(super) judges: bool,
}

pub(super) struct Judge<'a> {
    pub(super) days: &'a [DayErrors],
    pub(super) rule: usize,
    pub(super) scope: Scope,
    pub(super) redraws: usize,
    pub(super) limits: &'a Limits,
    pub(super) near: bool,
}

impl Judge<'_> {
    pub(super) fn marks(&self) -> Vec<Mark> {
        let asked = [
            ("A1", "never_clearly_worse", self.never_worse()),
            ("A2", "near_options_priced_fairly", self.near_options()),
            ("A3", "far_options_priced_fairly", self.far_options()),
        ];
        let of = |(name, asks, checks): (_, _, Vec<Check>)| Mark {
            name,
            asks,
            passed: all_that_judge(&checks),
            checks,
        };
        asked.into_iter().map(of).collect()
    }

    fn point(&self, day: &DayErrors, errors: &[f64], options: f64) -> Point {
        Point {
            date: day.date,
            simple: [errors[MOVES] / options, errors[KEEPS] / options],
            rule: errors[self.rule] / options,
        }
    }

    fn days_at(&self, after: After) -> impl Iterator<Item = &DayErrors> {
        let days = self.days.iter();
        days.filter(move |day| after != After::Close || day.days_left > 0)
    }

    fn means(&self, after: After, side: Side, wanted: impl Fn(&Row) -> bool) -> Vec<Point> {
        let counted = |row: &Row| {
            let marked = row.key.group.is_marked() == self.near && row.is_judged() && !row.settled;
            let sided = side.is_none_or(|way| row.key.way == way);
            row.key.after == after && marked && sided && wanted(row)
        };
        let of = |day| Some(self.point(day, &DayErrors::means(day, counted)?, 1.0));
        self.days_at(after).filter_map(of).collect()
    }

    fn fast(&self, after: After, side: Side) -> impl Iterator<Item = (&DayErrors, &Fast)> {
        let of_these = |day: &&DayErrors| (day.days_left <= 1) == self.near;
        let marked = self.days_at(after).filter(of_these);
        marked.flat_map(move |day| {
            let asked = move |fast: &&Fast| {
                let judged = fast.options > 0 && !fast.settled;
                fast.after == after && side.is_none_or(|way| fast.way == way) && judged
            };
            day.fast.iter().filter(asked).map(move |fast| (day, fast))
        })
    }

    pub(super) fn compared(&self) -> Vec<Compared> {
        let mut held = Vec::new();
        let free = self.scope == Scope::FreeDays;
        for after in After::MARKED {
            for side in SIDES {
                let whole = side.is_some() == free;
                let mut judged = |on, points: Vec<Point>, (judges, least): (bool, usize)| {
                    let mut dates: Vec<Date> = points.iter().map(|point| point.date).collect();
                    dates.dedup();
                    held.push(Compared {
                        after,
                        on,
                        side,
                        points,
                        judges: judges && dates.len() >= least,
                    });
                };
                let of_fast = |(day, fast): (&DayErrors, &Fast)| {
                    self.point(day, &fast.errors, f64::from(fast.options))
                };
                judged("all_days", self.means(after, side, |_| true), (whole, 0));
                judged(
                    "fast_days",
                    self.fast(after, side).map(of_fast).collect(),
                    (whole, 0),
                );
                let group = (whole && free, self.limits.least_days);
                let groups = Group::ALL.into_iter().filter(|held| held.is_marked());
                for held in groups.filter(|_| self.near) {
                    let points = self.means(after, side, |row| row.key.group == held);
                    judged(held.name(), points, group);
                }
                for hour in Hour::ALL {
                    let points = self.means(after, side, |row| row.hour == hour);
                    judged(hour.name(), points, group);
                }
                for distance in Distance::JUDGED {
                    let points = self.means(after, side, |row| row.distance == distance);
                    judged(distance.name(), points, group);
                }
            }
        }
        held
    }

    fn never_worse(&self) -> Vec<Check> {
        let held = self.compared();
        held.iter().map(|held| self.worse_by(held)).collect()
    }

    fn worse_by(&self, held: &Compared) -> Check {
        let mut dates: Vec<Date> = held.points.iter().map(|point| point.date).collect();
        dates.dedup();
        let asked = Check {
            after: held.after,
            on: held.on,
            way: named(held.side),
            what: "",
            found: None,
            range: None,
            needed: self.limits.worse_by,
            days: dates.len(),
            judges: held.judges,
            passed: false,
        };
        asked.at_most("worse_than_the_better_simple_rule_by", worse(&held.points))
    }

    pub(super) fn near_paid(&self) -> Vec<Paid> {
        let each = After::MARKED.into_iter();
        let each = each.flat_map(|after| Way::ALL.map(|way| (after, way)));
        let of = |(after, way)| Paid {
            after,
            on: "near_options",
            way,
            days: self.sold(after, way, |fast| &fast.near, |near| near.time_value),
            needed: self.limits.near_options,
            judges: true,
        };
        each.map(of).collect()
    }

    pub(super) fn far_paid(&self) -> Vec<Paid> {
        let mut held = Vec::new();
        for after in After::MARKED {
            for way in Way::ALL {
                let puts = self.sold(after, way, |fast| &fast.far_puts, |far| far.real);
                let calls = self.sold(after, way, |fast| &fast.far_calls, |far| far.real);
                for (on, days, judges) in [
                    ("far_puts", puts, way == Way::Fall),
                    ("far_calls", calls, way == Way::Rise),
                ] {
                    held.push(Paid {
                        after,
                        on,
                        way,
                        days,
                        needed: self.limits.far_options,
                        judges,
                    });
                }
            }
        }
        held
    }

    fn near_options(&self) -> Vec<Check> {
        let held = self.near_paid();
        held.iter().map(|paid| self.fairly(paid)).collect()
    }

    fn far_options(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        for paid in self.far_paid() {
            checks.push(self.fairly(&paid));
            if self.scope == Scope::FreeDays {
                checks.extend(self.without(&paid));
            }
        }
        checks
    }

    fn sold(
        &self,
        after: After,
        way: Way,
        of: impl Fn(&Fast) -> &Priced,
        by: impl Fn(&Priced) -> f64,
    ) -> Vec<Sold> {
        let held = self.fast(after, Some(way)).filter_map(|(day, fast)| {
            let sums = of(fast);
            (sums.options > 0).then(|| Sold {
                date: day.date,
                off: sums.predicted[self.rule] - sums.real,
                by: by(sums),
            })
        });
        held.collect()
    }

    fn fairly(&self, paid: &Paid) -> Check {
        let days = &paid.days;
        let mut ratios = Vec::new();
        let (after, way) = (paid.after as u64, paid.way as u64);
        let place = after * 4 + way * 2 + u64::from(paid.on == "far_calls");
        drawn(days.len(), self.redraws, SEED ^ place, |counts| {
            let again = days.iter().zip(counts);
            let again = again.map(|(day, count)| Sold {
                off: day.off * f64::from(*count),
                by: day.by * f64::from(*count),
                ..*day
            });
            ratios.extend(off(&again.collect::<Vec<Sold>>()));
        });
        let asked = Check {
            after: paid.after,
            on: paid.on,
            way: paid.way.name(),
            what: "",
            found: None,
            range: middle_90(ratios),
            needed: paid.needed,
            days: days.len(),
            judges: paid.judges,
            passed: false,
        };
        match self.scope {
            Scope::FreeDays => asked.within("off_by", off(days)),
            Scope::Year2024 | Scope::Sensex => asked.range_reaches("range_of_off_by", off(days)),
        }
    }

    fn without(&self, paid: &Paid) -> [Check; 2] {
        let [other_years, others] = left_out(&paid.days, self.limits);
        [
            ("off_by_without_the_year", other_years),
            ("off_by_without_the_best_days", others),
        ]
        .map(|(what, days)| {
            let found = off(&days);
            let check = self.fairly(&Paid {
                days,
                needed: self.limits.far_options_without,
                ..*paid
            });
            check.within(what, found)
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/marks.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/marks_left_out.rs"]
mod left_out_tests;
