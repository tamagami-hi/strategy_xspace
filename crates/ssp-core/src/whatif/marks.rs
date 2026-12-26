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
    };
    let asked = [
        ("A1", "never_clearly_worse", judge.never_worse()),
        ("A2", "near_options_priced_fairly", judge.near_options()),
        ("A3", "far_options_priced_fairly", judge.far_options()),
    ];
    let of = |(name, asks, checks): (_, _, Vec<Check>)| Mark {
        name,
        asks,
        passed: all_that_judge(&checks),
        checks,
    };
    asked.into_iter().map(of).collect()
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
struct Point {
    date: Date,
    simple: [f64; 2],
    rule: f64,
}

#[derive(Debug, Clone, Copy)]
struct Sold {
    date: Date,
    off: f64,
    by: f64,
}

fn off(days: &[Sold]) -> Option<f64> {
    let (off, by) = days
        .iter()
        .fold((0.0, 0.0), |(off, by), day| (off + day.off, by + day.by));
    (by > 0.0).then(|| off / by)
}

struct Judge<'a> {
    days: &'a [DayErrors],
    rule: usize,
    scope: Scope,
    redraws: usize,
    limits: &'a Limits,
}

impl Judge<'_> {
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
            let marked = row.key.group.is_marked() && row.is_judged() && !row.settled;
            let sided = side.is_none_or(|way| row.key.way == way);
            row.key.after == after && marked && sided && wanted(row)
        };
        let of = |day| Some(self.point(day, &DayErrors::means(day, counted)?, 1.0));
        self.days_at(after).filter_map(of).collect()
    }

    fn fast(&self, after: After, side: Side) -> impl Iterator<Item = (&DayErrors, &Fast)> {
        let marked = self.days_at(after).filter(|day| day.days_left <= 1);
        marked.flat_map(move |day| {
            let asked = move |fast: &&Fast| {
                let judged = fast.options > 0 && !fast.settled;
                fast.after == after && side.is_none_or(|way| fast.way == way) && judged
            };
            day.fast.iter().filter(asked).map(move |fast| (day, fast))
        })
    }

    fn never_worse(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        let free = self.scope == Scope::FreeDays;
        for after in After::MARKED {
            for side in SIDES {
                let whole = side.is_some() == free;
                let mut judged = |on, points: Vec<Point>, judging| {
                    checks.push(self.worse_by((after, on, side), &points, judging));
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
                for held in Group::ALL.into_iter().filter(|held| held.is_marked()) {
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
        checks
    }

    fn worse_by(
        &self,
        (after, on, side): (After, &'static str, Side),
        points: &[Point],
        (judges, least): (bool, usize),
    ) -> Check {
        let sum = |of: &dyn Fn(&Point) -> f64| points.iter().map(of).sum::<f64>();
        let better = [MOVES, KEEPS]
            .map(|simple| sum(&|point| point.simple[simple]))
            .into_iter()
            .fold(f64::MAX, f64::min);
        let rule = sum(&|point| point.rule);
        let worse = match (points.is_empty(), better > 0.0) {
            (true, _) => None,
            (false, true) => Some(rule / better - 1.0),
            (false, false) => (rule <= 0.0).then_some(0.0),
        };
        let mut dates: Vec<Date> = points.iter().map(|point| point.date).collect();
        dates.dedup();
        let asked = Check {
            after,
            on,
            way: named(side),
            what: "",
            found: None,
            range: None,
            needed: self.limits.worse_by,
            days: dates.len(),
            judges: judges && dates.len() >= least,
            passed: false,
        };
        asked.at_most("worse_than_the_better_simple_rule_by", worse)
    }

    fn near_options(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        for after in After::MARKED {
            for way in Way::ALL {
                let near = |fast: &Fast| fast.near.clone();
                let days = self.sold(after, way, near, |near| near.time_value);
                let asked = ("near_options", after, way, true);
                checks.push(self.fairly(asked, &days, self.limits.near_options));
            }
        }
        checks
    }

    fn far_options(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        for after in After::MARKED {
            for way in Way::ALL {
                let puts = |fast: &Fast| fast.far_puts.clone();
                let calls = |fast: &Fast| fast.far_calls.clone();
                let puts = self.sold(after, way, puts, |far| far.real);
                let calls = self.sold(after, way, calls, |far| far.real);
                for (on, days, judges) in [
                    ("far_puts", puts, way == Way::Fall),
                    ("far_calls", calls, way == Way::Rise),
                ] {
                    let asked = (on, after, way, judges);
                    checks.push(self.fairly(asked, &days, self.limits.far_options));
                    if self.scope == Scope::FreeDays {
                        checks.extend(self.without(asked, &days));
                    }
                }
            }
        }
        checks
    }

    fn sold(
        &self,
        after: After,
        way: Way,
        of: impl Fn(&Fast) -> Priced,
        by: impl Fn(&Priced) -> f64,
    ) -> Vec<Sold> {
        let held = self.fast(after, Some(way)).filter_map(|(day, fast)| {
            let sums = of(fast);
            (sums.options > 0).then(|| Sold {
                date: day.date,
                off: sums.predicted[self.rule] - sums.real,
                by: by(&sums),
            })
        });
        held.collect()
    }

    fn fairly(
        &self,
        (on, after, way, judges): (&'static str, After, Way, bool),
        days: &[Sold],
        needed: f64,
    ) -> Check {
        let mut ratios = Vec::new();
        let place = after as u64 * 4 + way as u64 * 2 + u64::from(on == "far_calls");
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
            after,
            on,
            way: way.name(),
            what: "",
            found: None,
            range: middle_90(ratios),
            needed,
            days: days.len(),
            judges,
            passed: false,
        };
        match self.scope {
            Scope::FreeDays => asked.within("off_by", off(days)),
            Scope::Year2024 | Scope::Sensex => asked.range_reaches("range_of_off_by", off(days)),
        }
    }

    fn without(&self, asked: (&'static str, After, Way, bool), days: &[Sold]) -> [Check; 2] {
        let year = self.limits.year_left_out;
        let other_years = days.iter().filter(|day| day.date.year() != year);
        let other_years: Vec<Sold> = other_years.copied().collect();
        let left_out = self.limits.best_days_left_out.min(days.len());
        let mut lowest_gone = days.to_vec();
        lowest_gone.sort_by(|a, b| a.off.total_cmp(&b.off));
        let highest_gone = lowest_gone[..days.len() - left_out].to_vec();
        lowest_gone.drain(..left_out);
        let size = |held: &[Sold]| off(held).map_or(0.0, f64::abs);
        let others = match size(&highest_gone) > size(&lowest_gone) {
            true => highest_gone,
            false => lowest_gone,
        };
        [
            ("off_by_without_the_year", other_years),
            ("off_by_without_the_best_days", others),
        ]
        .map(|(what, held)| {
            let check = self.fairly(asked, &held, self.limits.far_options_without);
            check.within(what, off(&held))
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/marks.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/marks_left_out.rs"]
mod left_out_tests;
