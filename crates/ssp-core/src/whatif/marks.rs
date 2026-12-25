use crate::whatif::errors::{DayErrors, Distance, Far, Fast, Hour, KEEPS, MOVES, Row, SIMPLE};
use crate::whatif::form::{After, Group, Way};
use crate::whatif::lock::sha256_hex;
use crate::whatif::redraw::{SEED, share_above_zero};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Limits {
    pub gain_on_all_days: f64,
    pub gain_on_fast_days: f64,
    pub redraws_above_zero: f64,
    pub fast_days_won: f64,
    pub best_days_left_out: usize,
    pub year_left_out: i32,
    pub worst_group: f64,
    pub far_options: f64,
}

impl Limits {
    pub const PLAN: Self = Self {
        gain_on_all_days: 0.05,
        gain_on_fast_days: 0.15,
        redraws_above_zero: 0.95,
        fast_days_won: 0.60,
        best_days_left_out: 2,
        year_left_out: 2020,
        worst_group: 0.05,
        far_options: 0.10,
    };

    pub fn sha256(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    FreeDays,
    Year2024,
    Sensex,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub after: After,
    pub on: &'static str,
    pub against: Option<&'static str>,
    pub what: &'static str,
    pub found: Option<f64>,
    pub needed: f64,
    pub days: usize,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub name: &'static str,
    pub passed: bool,
    pub checks: Vec<Check>,
}

pub fn marks(days: &[DayErrors], rule: usize, scope: Scope, redraws: usize) -> Vec<Mark> {
    let judge = Judge {
        days,
        rule,
        scope,
        redraws,
        limits: Limits::PLAN,
    };
    let every = |_: &Point| true;
    let without_the_year = |point: &Point| point.year != judge.limits.year_left_out;
    let first = ("A1", judge.gains(&[ALL_DAYS], Kept::All, every));
    let second = ("A2", judge.gains(judge.fast_sets(), Kept::All, every));
    let third = || ("A3", judge.redrawn());
    let fourth = || ("A4", judge.wins(Kept::All, every));
    let again = |kept, days: &dyn Fn(&Point) -> bool| {
        let mut checks = judge.gains(judge.fast_sets(), kept, days);
        checks.extend(judge.wins(kept, days));
        checks
    };
    let fifth = || ("A5", again(Kept::WithoutTheBest, &every));
    let sixth = || ("A6", again(Kept::All, &without_the_year));
    let seventh = || ("A7", judge.groups());
    let eighth = || ("A8", judge.far_options());
    let asked = match scope {
        Scope::Sensex => vec![first, second],
        Scope::Year2024 => vec![
            first,
            second,
            third(),
            fourth(),
            fifth(),
            seventh(),
            eighth(),
        ],
        Scope::FreeDays => vec![
            first,
            second,
            third(),
            fourth(),
            fifth(),
            sixth(),
            seventh(),
            eighth(),
        ],
    };
    asked
        .into_iter()
        .map(|(name, checks)| Mark {
            name,
            passed: !checks.is_empty() && checks.iter().all(|check| check.passed),
            checks,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    year: i32,
    simple: [f64; SIMPLE],
    rule: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Set {
    AllDays,
    Fast(Option<Way>),
}

type Named = (&'static str, Set);

const ALL_DAYS: Named = ("all_days", Set::AllDays);
const EACH_WAY: [Named; 2] = [
    ("fast_falls", Set::Fast(Some(Way::Fall))),
    ("fast_rises", Set::Fast(Some(Way::Rise))),
];
const TOGETHER: [Named; 1] = [("fast_days", Set::Fast(None))];
const RIVALS: [(&str, usize); SIMPLE] = [("m", MOVES), ("k", KEEPS)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    All,
    WithoutTheBest,
}

struct Judge<'a> {
    days: &'a [DayErrors],
    rule: usize,
    scope: Scope,
    redraws: usize,
    limits: Limits,
}

impl Judge<'_> {
    fn fast_sets(&self) -> &'static [Named] {
        match self.scope {
            Scope::FreeDays => &EACH_WAY,
            Scope::Year2024 | Scope::Sensex => &TOGETHER,
        }
    }

    fn point(&self, day: &DayErrors, errors: &[f64], options: f64) -> Point {
        Point {
            year: day.date.year(),
            simple: [errors[MOVES] / options, errors[KEEPS] / options],
            rule: errors[self.rule] / options,
        }
    }

    fn means(&self, after: After, wanted: impl Fn(&Row) -> bool) -> Vec<Point> {
        let counted = |row: &Row| {
            row.key.after == after && row.key.group.is_marked() && row.is_judged() && wanted(row)
        };
        self.days
            .iter()
            .filter_map(|day| Some(self.point(day, &day.means(counted)?, 1.0)))
            .collect()
    }

    fn fast(&self, after: After, way: Option<Way>) -> impl Iterator<Item = (&DayErrors, &Fast)> {
        let marked = self.days.iter().filter(|day| day.days_left <= 1);
        marked.flat_map(move |day| {
            let asked = move |fast: &&Fast| {
                fast.after == after && way.is_none_or(|way| fast.way == way) && fast.options > 0
            };
            day.fast.iter().filter(asked).map(move |fast| (day, fast))
        })
    }

    fn points(&self, set: Set, after: After) -> Vec<Point> {
        match set {
            Set::AllDays => self.means(after, |_| true),
            Set::Fast(way) => self
                .fast(after, way)
                .map(|(day, fast)| self.point(day, &fast.errors, f64::from(fast.options)))
                .collect(),
        }
    }

    fn each_rival(
        &self,
        sets: &[Named],
        kept: Kept,
        days: impl Fn(&Point) -> bool,
        mut check: impl FnMut(&[Point], usize, Check) -> Check,
    ) -> Vec<Check> {
        let mut checks = Vec::new();
        for after in After::MARKED {
            for (on, set) in sets {
                let points: Vec<Point> = self
                    .points(*set, after)
                    .into_iter()
                    .filter(|point| days(point))
                    .collect();
                for (against, rival) in RIVALS {
                    let points = self.kept(&points, kept, rival);
                    let asked = Check {
                        after,
                        on,
                        against: Some(against),
                        what: "",
                        found: None,
                        needed: 0.0,
                        days: points.len(),
                        passed: false,
                    };
                    checks.push(check(&points, rival, asked));
                }
            }
        }
        checks
    }

    fn kept(&self, points: &[Point], kept: Kept, rival: usize) -> Vec<Point> {
        let mut held = points.to_vec();
        if kept == Kept::WithoutTheBest {
            let gain = |point: &Point| point.simple[rival] - point.rule;
            held.sort_by(|a, b| gain(b).total_cmp(&gain(a)));
            held.drain(..self.limits.best_days_left_out.min(held.len()));
        }
        held
    }

    fn gains(&self, sets: &[Named], kept: Kept, days: impl Fn(&Point) -> bool) -> Vec<Check> {
        let needed = match sets {
            [(_, Set::AllDays)] => self.limits.gain_on_all_days,
            _ => self.limits.gain_on_fast_days,
        };
        self.each_rival(sets, kept, days, |points, rival, check| {
            let sum = |of: &dyn Fn(&Point) -> f64| points.iter().map(of).sum::<f64>();
            let simple = sum(&|point| point.simple[rival]);
            let rule = sum(&|point| point.rule);
            check.at_least("gain", (simple > 0.0).then(|| 1.0 - rule / simple), needed)
        })
    }

    fn redrawn(&self) -> Vec<Check> {
        let mut sets = vec![ALL_DAYS];
        sets.extend(self.fast_sets());
        let mut stream = SEED;
        let every = |_: &Point| true;
        self.each_rival(&sets, Kept::All, every, |points, rival, check| {
            stream = stream.wrapping_add(1);
            let gains: Vec<f64> = points
                .iter()
                .map(|point| point.simple[rival] - point.rule)
                .collect();
            let share = share_above_zero(&gains, self.redraws, stream);
            check.at_least("redraws_above_zero", share, self.limits.redraws_above_zero)
        })
    }

    fn wins(&self, kept: Kept, days: impl Fn(&Point) -> bool) -> Vec<Check> {
        self.each_rival(self.fast_sets(), kept, days, |points, rival, check| {
            let won = points
                .iter()
                .filter(|point| point.rule < point.simple[rival]);
            let share = won.count() as f64 / points.len() as f64;
            check.at_least(
                "days_won",
                (!points.is_empty()).then_some(share),
                self.limits.fast_days_won,
            )
        })
    }

    fn groups(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        for after in After::MARKED {
            let mut judged = |on: &'static str, points: Vec<Point>| {
                let sum = |of: &dyn Fn(&Point) -> f64| points.iter().map(of).sum::<f64>();
                let better = RIVALS
                    .map(|(_, rival)| sum(&|point| point.simple[rival]))
                    .into_iter()
                    .fold(f64::MAX, f64::min);
                let rule = sum(&|point| point.rule);
                let worse = match (points.is_empty(), better > 0.0) {
                    (true, _) => None,
                    (false, true) => Some(rule / better - 1.0),
                    (false, false) => (rule <= 0.0).then_some(0.0),
                };
                checks.push(Check {
                    after,
                    on,
                    against: Some("the_better"),
                    what: "worse_by",
                    found: worse,
                    needed: self.limits.worst_group,
                    days: points.len(),
                    passed: worse.is_some_and(|worse| worse <= self.limits.worst_group),
                });
            };
            for group in Group::ALL.into_iter().filter(|group| group.is_marked()) {
                judged(
                    group.name(),
                    self.means(after, |row| row.key.group == group),
                );
            }
            for hour in Hour::ALL {
                judged(hour.name(), self.means(after, |row| row.hour == hour));
            }
            for distance in Distance::JUDGED {
                judged(
                    distance.name(),
                    self.means(after, |row| row.distance == distance),
                );
            }
        }
        checks
    }

    fn far_options(&self) -> Vec<Check> {
        type Side = fn(&Fast) -> &Far;
        let asked: [(&'static str, Way, Side); 4] = [
            ("puts_on_fast_falls", Way::Fall, |fast| &fast.puts),
            ("calls_on_fast_falls", Way::Fall, |fast| &fast.calls),
            ("puts_on_fast_rises", Way::Rise, |fast| &fast.puts),
            ("calls_on_fast_rises", Way::Rise, |fast| &fast.calls),
        ];
        let mut checks = Vec::new();
        for after in After::MARKED {
            for (on, way, side) in asked {
                let (mut real, mut predicted, mut days) = (0.0, 0.0, 0);
                for (_, fast) in self.fast(after, Some(way)) {
                    let far = side(fast);
                    if far.options > 0 {
                        real += far.real;
                        predicted += far.predicted[self.rule];
                        days += 1;
                    }
                }
                let off = (real > 0.0).then(|| predicted / real - 1.0);
                checks.push(Check {
                    after,
                    on,
                    against: None,
                    what: "off_by",
                    found: off,
                    needed: self.limits.far_options,
                    days,
                    passed: off.is_some_and(|off| off.abs() <= self.limits.far_options),
                });
            }
        }
        checks
    }
}

impl Check {
    fn at_least(self, what: &'static str, found: Option<f64>, needed: f64) -> Self {
        Self {
            what,
            found,
            needed,
            passed: found.is_some_and(|found| found >= needed),
            ..self
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/marks.rs"]
mod tests;
