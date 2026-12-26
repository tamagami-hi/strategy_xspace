use crate::whatif::cut::Cut;
use crate::whatif::equations::solved;
use crate::whatif::errors::{Dialled, NO_DIAL};
use crate::whatif::form::{After, Group, Key, Way};
use crate::whatif::judge::{Judged, Missed, add_missed};
use crate::whatif::own::left_over;
use crate::whatif::rules::{Ahead, Rule};
use std::collections::BTreeMap;
use time::Date;

pub const NUMBERS: usize = 3;
pub const KINDS: usize = 3;
const HALVED_AFTER: [f64; 6] = [3.0, 5.0, 10.0, 20.0, 40.0, 80.0];
const PULLS: [f64; 4] = [0.3, 1.0, 3.0, 10.0];
pub(super) const AN_HOUR: f64 = 60.0;
const A_LITTLE: f64 = 0.01;
const NOT_READ: &str = "smile_outside_the_rule_s";

pub type Step = [f64; NUMBERS];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Miss {
    pub by: Step,
    pub missed: f64,
}

impl Miss {
    fn left(&self, step: &Step) -> f64 {
        self.missed
            - self
                .by
                .iter()
                .zip(step)
                .map(|(by, step)| by * step)
                .sum::<f64>()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayMisses {
    pub date: Date,
    pub days_left: usize,
    pub misses: Vec<Miss>,
    pub unread: Missed,
}

impl DayMisses {
    fn kind(&self) -> usize {
        self.days_left.min(KINDS - 1)
    }

    fn mean(&self, of: impl Fn(&Miss) -> f64) -> Option<f64> {
        let misses = self.misses.len();
        (misses > 0).then(|| self.misses.iter().map(of).sum::<f64>() / misses as f64)
    }

    fn missed(&self, step: &Step) -> Option<f64> {
        self.mean(|miss| miss.left(step).abs())
    }
}

pub fn misses_of(day: &Judged, start_every: u64, rules: &[&dyn Dialled]) -> Vec<DayMisses> {
    let mut held = vec![(Vec::new(), Missed::new()); rules.len()];
    for start in day.starts(start_every) {
        let end = After::Sixty.end(start, day.hours.close);
        let Some(end) = end.filter(|end| day.is_before_the_average(*end)) else {
            continue;
        };
        let cuts = day.cut(start).and_then(|then| Ok((then, day.cut(end)?)));
        for (rule, (misses, unread)) in rules.iter().zip(&mut held) {
            let read = cuts.as_ref().map_err(|reason| *reason);
            match read.and_then(|(then, now)| miss(day, start, (then, now), *rule)) {
                Ok(miss) => misses.push(miss),
                Err(reason) => *unread.entry(reason.to_string()).or_default() += 1,
            }
        }
    }
    let of_day = held.into_iter().map(|(misses, unread)| DayMisses {
        date: day.day.date,
        days_left: day.day.days_left,
        misses,
        unread,
    });
    of_day.collect()
}

fn miss(
    day: &Judged,
    start: u64,
    (then, now): (&Cut, &Cut),
    rule: &dyn Dialled,
) -> Result<Miss, &'static str> {
    let ahead = Ahead::new(then, now.moment);
    let way = Way::of(then.moment.index, now.moment.index);
    let key = Key {
        after: After::Sixty,
        group: Group::of(&day.day, day.clock().settles(), start),
        way,
    };
    let rule = rule.rule(key, AN_HOUR, day.vix, ahead.usual_days());
    let rule = rule.ok_or(NO_DIAL)?;
    let read = |rule: Rule| left_over(&ahead, now, rule).ok_or(NOT_READ);
    let told = read(rule)?;
    let more = read(rule.stepped(0.0, A_LITTLE))?;
    if more.real != told.real {
        return Err(NOT_READ);
    }
    let by_the_answer = ((told.height - more.height).exp() - 1.0) / A_LITTLE;
    Ok(Miss {
        by: match way {
            Way::Fall => [ahead.passed(), by_the_answer, 0.0],
            Way::Rise => [ahead.passed(), 0.0, by_the_answer],
        },
        missed: told.height,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follows {
    pub halved_after: f64,
    pub pull: f64,
}

impl Follows {
    pub fn tried() -> impl Iterator<Item = Self> {
        HALVED_AFTER.into_iter().flat_map(|halved_after| {
            PULLS
                .into_iter()
                .map(move |pull| Self { halved_after, pull })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Kind {
    trading_days_apart: f64,
    sizes: Step,
}

fn kinds(before: &[(usize, &DayMisses)]) -> [Kind; KINDS] {
    std::array::from_fn(|kind| {
        let held = before.iter().map(|(_, day)| day);
        let held = held.filter(|day| day.kind() == kind && !day.misses.is_empty());
        let days = held.clone().count().max(1) as f64;
        let size = |number: usize| {
            let squares = held
                .clone()
                .filter_map(|day| day.mean(|miss| miss.by[number].powi(2)));
            (squares.sum::<f64>() / days).sqrt()
        };
        Kind {
            trading_days_apart: before.len() as f64 / days,
            sizes: std::array::from_fn(size).map(|size| if size > 0.0 { size } else { 1.0 }),
        }
    })
}

#[derive(Debug, Clone, Copy, Default)]
struct Sums {
    place: usize,
    of_the_columns: [Step; NUMBERS],
    of_the_missed: Step,
}

impl Sums {
    fn fade(&mut self, place: usize, half: f64) {
        let times = 0.5_f64.powf((place - self.place) as f64 / half);
        let every = self.of_the_columns.iter_mut().flatten();
        every
            .chain(&mut self.of_the_missed)
            .for_each(|sum| *sum *= times);
        self.place = place;
    }

    fn step(&self, pull: f64) -> Step {
        let row = |at: usize| {
            let mut row = self.of_the_columns[at].to_vec();
            row[at] += pull;
            row.push(self.of_the_missed[at]);
            row
        };
        let found = solved((0..NUMBERS).map(row).collect());
        std::array::from_fn(|at| found.as_ref().map_or(0.0, |found| found[at]))
    }

    fn add(&mut self, day: &DayMisses, sizes: &Step) {
        let share = 1.0 / day.misses.len().max(1) as f64;
        for miss in &day.misses {
            let by: Step = std::array::from_fn(|at| miss.by[at] / sizes[at]);
            for (at, sums) in self.of_the_columns.iter_mut().enumerate() {
                for (sum, by_too) in sums.iter_mut().zip(by) {
                    *sum += share * by[at] * by_too;
                }
                self.of_the_missed[at] += share * by[at] * miss.missed;
            }
        }
    }
}

fn walk(days: &[(usize, &DayMisses)], kinds: &[Kind; KINDS], follows: Follows) -> Vec<Step> {
    let mut sums = [Sums::default(); KINDS];
    let each = days.iter().map(|(place, day)| {
        let (kind, sums) = (&kinds[day.kind()], &mut sums[day.kind()]);
        sums.fade(*place, follows.halved_after * kind.trading_days_apart);
        let step = sums.step(follows.pull);
        sums.add(day, &kind.sizes);
        std::array::from_fn(|at| step[at] / kind.sizes[at])
    });
    each.collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearFollowed {
    pub year: i32,
    pub days_before: usize,
    pub follows: Option<Follows>,
    pub missed_without: Option<f64>,
    pub missed_with: Option<f64>,
    pub starts_not_read: Missed,
    pub steps: BTreeMap<Date, (usize, Step)>,
}

pub fn followed(year: i32, days: &[&DayMisses], trading: &[Date]) -> YearFollowed {
    let placed = days.iter().filter(|day| day.date.year() <= year);
    let placed: Vec<(usize, &DayMisses)> = placed
        .map(|day| (trading.partition_point(|date| *date < day.date), *day))
        .collect();
    let first = placed.partition_point(|(_, day)| day.date.year() < year);
    let before = &placed[..first];
    let kinds = kinds(before);
    let missed = |steps: &[Step]| {
        let each = before.iter().zip(steps);
        let each: Vec<f64> = each
            .filter_map(|((_, day), step)| day.missed(step))
            .collect();
        (!each.is_empty()).then(|| each.iter().sum::<f64>() / each.len() as f64)
    };
    let missed_without = missed(&vec![Step::default(); first]);
    let tried = Follows::tried()
        .filter_map(|follows| Some((missed(&walk(before, &kinds, follows))?, follows)));
    let least = tried.min_by(|(a, _), (b, _)| a.total_cmp(b));
    let least = least.filter(|(least, _)| missed_without.is_some_and(|without| *least < without));
    let steps = match least {
        Some((_, follows)) => walk(&placed, &kinds, follows),
        None => vec![Step::default(); placed.len()],
    };
    let mut starts_not_read = Missed::new();
    for (_, day) in &placed {
        add_missed(&mut starts_not_read, &day.unread);
    }
    let in_year = placed.iter().zip(steps).skip(first);
    YearFollowed {
        year,
        days_before: first,
        follows: least.map(|(_, follows)| follows),
        missed_without,
        missed_with: least.map(|(missed, _)| missed).or(missed_without),
        starts_not_read,
        steps: in_year
            .map(|((_, day), step)| (day.date, (day.kind(), step)))
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/following.rs"]
pub(crate) mod tests;
