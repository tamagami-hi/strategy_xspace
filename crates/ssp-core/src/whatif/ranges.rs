use crate::whatif::hours_after::{AFTER, HoursAfter, Sums, beside};
use crate::whatif::luck::{Stands, band, pairs, pairs_by_luck};
use crate::whatif::seen::{AtTheEnd, EDGE, ENDS, RIVALS, Seen};
use crate::whatif::ways::WHOLE;
use serde_json::{Value, json};

const SEED: u64 = 0x5E34_2026_1227;
const FIVE_IN_100: usize = 20;
const A_QUARTER: usize = 4;
const MANY_DAYS: usize = 140;
const MANY_FOR_THE_HALF: usize = 400;
const EVERY_TIME: f64 = 0.99;
const TO_WATCH: f64 = 0.95;
const TURNS: f64 = 0.98;
const WITHIN_A_TENTH: f64 = 0.10;
const AFTER_WITHIN: [f64; 2] = [0.075, 0.10];
pub const THIRDS: [&str; 3] = ["calm", "middle", "nervous"];
const LEFT: [&str; 3] = ["expiry_day", "1_day_left", "2_or_more_left"];
const FROM_AN_HOUR: usize = 1;

type IsOutside = fn(Stands, usize) -> bool;
const SIDES: [(&str, IsOutside); 2] = [("below", Stands::is_below), ("above", Stands::is_above)];

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub mark: &'static str,
    pub what: String,
    pub group: &'static str,
    pub days: usize,
    pub found: f64,
    pub band: [f64; 2],
    pub passes: bool,
    pub word: Option<&'static str>,
}

impl Mark {
    fn of(
        (mark, what, group): (&'static str, &str, &'static str),
        days: usize,
        (found, band): (f64, [f64; 2]),
    ) -> Self {
        Self {
            mark,
            what: what.to_string(),
            group,
            days,
            found,
            band,
            passes: band[0] <= found && found <= band[1],
            word: None,
        }
    }

    fn with(self, word: Option<&'static str>) -> Self {
        Self { word, ..self }
    }

    pub fn json(&self) -> Value {
        json!({
            "mark": self.mark,
            "what": self.what,
            "group": self.group,
            "days": self.days,
            "found": self.found,
            "band": self.band,
            "passes": self.passes,
            "word": self.word,
        })
    }
}

fn counts(shares: &[f64], level: f64) -> [f64; 2] {
    band(shares, level).map(|count| count as f64)
}

fn alike(days: usize, share: f64, level: f64) -> [f64; 2] {
    counts(&vec![share; days], level)
}

struct Group<'a> {
    name: &'static str,
    days: Vec<&'a Seen>,
}

fn groups(seen: &[Seen]) -> Vec<Group<'_>> {
    let of = |name: &'static str, holds: &dyn Fn(&Seen) -> bool| Group {
        name,
        days: seen.iter().filter(|day| holds(day)).collect(),
    };
    let mut groups = vec![of("all_days", &|_| true)];
    let thirds = THIRDS.iter().enumerate();
    groups.extend(thirds.map(|(third, name)| of(name, &|day| day.third == Some(third))));
    let left = LEFT.iter().enumerate();
    groups.extend(left.map(|(left, name)| of(name, &|day| day.days_left.min(2) == left)));
    groups
}

impl Group<'_> {
    fn at(&self, end: usize) -> Vec<&AtTheEnd> {
        let ends = self.days.iter();
        ends.filter_map(|day| day.ends[end].as_ref()).collect()
    }

    fn is_all(&self) -> bool {
        self.name == "all_days"
    }

    fn ranges(&self, marks: &mut Vec<Mark>) {
        for (end, (name, _)) in ENDS.iter().enumerate().skip(FROM_AN_HOUR) {
            let at = self.at(end);
            let held = |one_in: usize| {
                let within = at.iter().filter(|at| at.stands.is_within(one_in));
                within.count() as f64
            };
            let days = at.len();
            if days == 0 {
                continue;
            }
            let many = self.is_all() || days >= MANY_DAYS;
            let ninety = match many {
                true => [0.85, 0.95].map(|share| share * days as f64),
                false => alike(days, 0.9, TO_WATCH),
            };
            let mark = Mark::of(("B1", name, self.name), days, (held(FIVE_IN_100), ninety));
            marks.push(mark.with((!many).then_some("few_days")));
            if self.is_all() || days >= MANY_FOR_THE_HALF {
                let half = [0.45, 0.55].map(|share| share * days as f64);
                let mark = ("B2", *name, self.name);
                marks.push(Mark::of(mark, days, (held(A_QUARTER), half)));
            }
        }
    }

    fn edges(&self, marks: &mut Vec<Mark>) {
        for (end, (name, _)) in ENDS.iter().enumerate() {
            let at = self.at(end);
            if at.is_empty() {
                continue;
            }
            for (side, is_outside) in SIDES {
                let outside = at.iter().filter(|at| is_outside(at.stands, EDGE)).count() as f64;
                let one = 1.0 / EDGE as f64;
                let bands = [EVERY_TIME, TO_WATCH].map(|level| alike(at.len(), one, level));
                let what = format!("{side} at {name}");
                let mark = Mark::of(("B3", &what, self.name), at.len(), (outside, bands[0]));
                let narrow = bands[1][0] <= outside && outside <= bands[1][1];
                let watch = (mark.passes && !narrow).then_some("to_watch");
                marks.push(mark.with(watch));
            }
        }
    }
}

fn in_a_row(all: &Group<'_>, marks: &mut Vec<Mark>) {
    for (end, (name, _)) in ENDS.iter().enumerate().skip(FROM_AN_HOUR) {
        let missed: Vec<bool> = all
            .at(end)
            .iter()
            .map(|at| !at.stands.is_within(FIVE_IN_100))
            .collect();
        let luck = pairs_by_luck(&missed, TO_WATCH, SEED).map(|count| count as f64);
        let found = (pairs(&missed) as f64, luck);
        marks.push(Mark::of(("B7", name, all.name), missed.len(), found));
    }
}

fn whole_days(all: &Group<'_>, marks: &mut Vec<Mark>) {
    let days = all.days.len();
    let allowed = alike(days, 1.0 / FIVE_IN_100 as f64, EVERY_TIME);
    for (of, name) in WHOLE.iter().enumerate() {
        for (side, is_outside) in SIDES {
            let outside = all.days.iter();
            let outside = outside.filter(|day| is_outside(day.whole[of], FIVE_IN_100));
            let what = format!("{name} {side}");
            let found = (outside.count() as f64, allowed);
            marks.push(Mark::of(("B6", &what, all.name), days, found));
        }
    }
}

fn sharp(all: &Group<'_>, marks: &mut Vec<Mark>) {
    for (end, (name, _)) in ENDS.iter().enumerate().skip(FROM_AN_HOUR) {
        let at = all.at(end);
        let mean = |of: &dyn Fn(&AtTheEnd) -> f64| {
            at.iter().map(|at| of(at)).sum::<f64>() / at.len().max(1) as f64
        };
        let own = mean(&|at| at.miss);
        for (rival, beside) in RIVALS.iter().enumerate() {
            let what = format!("{name} beside {beside}");
            let least = mean(&|at| at.rivals[rival]);
            let mark = Mark::of(("B5", &what, all.name), at.len(), (own, [0.0, least]));
            marks.push(mark.with((rival == RIVALS.len() - 1).then_some("shown")));
        }
    }
}

fn widening(all: &Group<'_>, marks: &mut Vec<Mark>) {
    let each = || all.days.iter().flat_map(|day| &day.half_hours);
    let last = each().map(|half| half.of_the_day).max();
    for of_the_day in 0..=last.unwrap_or_default() {
        let here = || each().filter(|half| half.of_the_day == of_the_day);
        let (real, paths) = here().fold((0.0, 0.0), |(real, paths), half| {
            (real + half.real, paths + half.paths)
        });
        if paths > 0.0 {
            let minute = 9 * 60 + 15 + of_the_day * 30;
            let what = format!("from {:02}:{:02}", minute / 60, minute % 60);
            let allowed = [1.0 - WITHIN_A_TENTH, 1.0 + WITHIN_A_TENTH];
            let found = (real / paths, allowed);
            marks.push(Mark::of(("B8", &what, all.name), here().count(), found));
        }
    }
}

fn by_shares(all: &Group<'_>, marks: &mut Vec<Mark>) {
    let fast: Vec<_> = all.days.iter().map(|day| day.fast_and_outside).collect();
    let turned: Vec<_> = all.days.iter().filter_map(|day| day.turned).collect();
    for (mark, what, days, level) in [
        ("B4", "fast days that close outside", fast, TO_WATCH),
        ("B10", "days that turn", turned, TURNS),
    ] {
        let shares: Vec<f64> = days.iter().map(|day| day.paths).collect();
        let count = days.iter().filter(|day| day.real).count() as f64;
        let found = (count, counts(&shares, level));
        marks.push(Mark::of((mark, what, all.name), days.len(), found));
    }
}

fn after_an_hour(all: &Group<'_>, marks: &mut Vec<Mark>) {
    let (mut real, mut paths) = (HoursAfter::default(), HoursAfter::default());
    for day in &all.days {
        real = real.joined(&day.real_after, 1.0);
        paths = paths.joined(&day.paths_after, 1.0);
    }
    let parts: [(&str, &Sums, &Sums); 2] = [
        ("every hour", &real.every, &paths.every),
        ("where two runs meet", &real.at_a_join, &paths.at_a_join),
    ];
    let names = [
        format!("after {} beside {}", AFTER[0], AFTER[1]),
        format!("after {} beside {}", AFTER[2], AFTER[1]),
        format!("after {} beside {}", AFTER[0], AFTER[2]),
    ];
    for ((part, real, paths), within) in parts.into_iter().zip(AFTER_WITHIN) {
        let each = beside(real).into_iter().zip(beside(paths)).zip(&names);
        for ((came, drawn), name) in each {
            let hours = real.iter().map(|(_, count)| count).sum::<f64>() as usize;
            let allowed = [came * (1.0 - within), came * (1.0 + within)];
            let what = format!("{name}, {part}");
            marks.push(Mark::of(
                ("hour_after", &what, all.name),
                hours,
                (drawn, allowed),
            ));
        }
    }
}

pub fn marks(seen: &[Seen]) -> Vec<Mark> {
    let mut marks = Vec::new();
    let groups = groups(seen);
    for group in &groups {
        group.ranges(&mut marks);
    }
    for group in &groups[..=THIRDS.len()] {
        group.edges(&mut marks);
    }
    let all = &groups[0];
    by_shares(all, &mut marks);
    sharp(all, &mut marks);
    whole_days(all, &mut marks);
    in_a_row(all, &mut marks);
    widening(all, &mut marks);
    after_an_hour(all, &mut marks);
    marks
}

pub fn gate(marks: &[Mark]) -> bool {
    let mut judging = marks.iter().filter(|mark| {
        mark.group == "all_days" && mark.mark != "hour_after" && mark.word != Some("shown")
    });
    judging.all(|mark| mark.passes)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ranges.rs"]
mod tests;
