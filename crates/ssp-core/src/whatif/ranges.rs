use crate::whatif::hours_after::{AFTER, HoursAfter, Sums, beside};
use crate::whatif::luck::{Stands, pairs, pairs_by_luck};
use crate::whatif::mark::{
    BY_LUCK, EVERY_TIME, FIVE_IN_100, MOST_TIMES, Mark, Named, SIDES, alike, counts, edges, ranges,
};
use crate::whatif::pin::PINNED;
use crate::whatif::priced_seen::EXPIRY_DAY_CLOSES_BY;
use crate::whatif::seen::{AtTheEnd, ENDS, RIVALS, Seen};
use crate::whatif::ways::WHOLE;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const ALL_DAYS: &str = "all_days";
const SEED: u64 = 0x5E34_2026_1227;
const TURNS: f64 = 0.98;
const WITHIN_A_TENTH: f64 = 0.10;
const AFTER_WITHIN: [f64; 2] = [0.075, 0.10];
pub const THIRDS: [&str; 3] = ["calm", "middle", "nervous"];
pub const LEFT: [&str; 3] = ["expiry_day", "1_day_left", "2_or_more_left"];
const FROM_AN_HOUR: usize = 1;
const JUDGING_RIVALS: usize = 2;
const HALF_HOURS: usize = 12;
const FAST: &str = "fast days that close outside";
const TURNED: &str = "days that turn";

struct Group<'a> {
    name: &'static str,
    days: Vec<&'a Seen>,
}

fn groups(seen: &[Seen]) -> Vec<Group<'_>> {
    let of = |name: &'static str, holds: &dyn Fn(&Seen) -> bool| Group {
        name,
        days: seen.iter().filter(|day| holds(day)).collect(),
    };
    let mut groups = vec![of(ALL_DAYS, &|_| true)];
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

    fn stands(&self, end: usize) -> Vec<Stands> {
        self.at(end).iter().map(|at| at.stands).collect()
    }

    fn named<'b>(&self, what: &'b str) -> Named<'b> {
        Named {
            what,
            group: self.name,
            all: self.name == ALL_DAYS,
        }
    }

    fn ranges(&self) -> impl Iterator<Item = Mark> + '_ {
        let ends = ENDS.iter().enumerate().skip(FROM_AN_HOUR);
        ends.flat_map(|(end, (name, _))| ranges(["B1", "B2"], self.named(name), &self.stands(end)))
    }

    fn edges(&self) -> impl Iterator<Item = Mark> + '_ {
        let ends = ENDS.iter().enumerate();
        ends.flat_map(|(end, (name, _))| edges("B3", self.named(name), &self.stands(end)))
    }
}

fn in_a_row(all: &Group<'_>, marks: &mut Vec<Mark>) {
    for (end, (name, _)) in ENDS.iter().enumerate().skip(FROM_AN_HOUR) {
        let missed: Vec<bool> = all
            .at(end)
            .iter()
            .map(|at| !at.stands.is_within(FIVE_IN_100))
            .collect();
        let band = |level: f64| [0.0, pairs_by_luck(&missed, level, SEED)[1] as f64];
        let found = (missed.len(), pairs(&missed) as f64);
        marks.push(Mark::by_luck(
            ("B7", name, all.name),
            found,
            MOST_TIMES,
            band,
        ));
    }
}

fn whole_days(all: &Group<'_>, marks: &mut Vec<Mark>) {
    let days = all.days.len();
    let band = |level: f64| alike(days, 1.0 / FIVE_IN_100 as f64, level);
    for (of, name) in WHOLE.iter().enumerate() {
        for (side, is_outside) in SIDES {
            let outside = all.days.iter();
            let outside = outside.filter(|day| is_outside(day.whole[of], FIVE_IN_100));
            let what = format!("{name} {side}");
            let found = (days, outside.count() as f64);
            let named = ("B6", &*what, all.name);
            marks.push(Mark::by_luck(named, found, EVERY_TIME, band));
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
            marks.push(mark.with((rival >= JUDGING_RIVALS).then_some("shown")));
        }
    }
}

fn clock_of(half_hour: usize) -> String {
    let minute = 9 * 60 + 15 + half_hour * 30;
    format!("from {:02}:{:02}", minute / 60, minute % 60)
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
            let what = clock_of(of_the_day);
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
        ("B4", FAST, fast, MOST_TIMES),
        ("B10", TURNED, turned, TURNS),
    ] {
        let shares: Vec<f64> = days.iter().map(|day| day.paths).collect();
        let found = (
            days.len(),
            days.iter().filter(|day| day.real).count() as f64,
        );
        let band = |level: f64| counts(&shares, level);
        marks.push(Mark::by_luck((mark, what, all.name), found, level, band));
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
        marks.extend(group.ranges());
    }
    for group in &groups[..=THIRDS.len()] {
        marks.extend(group.edges());
    }
    let all = &groups[0];
    by_shares(all, &mut marks);
    sharp(all, &mut marks);
    whole_days(all, &mut marks);
    in_a_row(all, &mut marks);
    widening(all, &mut marks);
    after_an_hour(all, &mut marks);
    let shown = groups[THIRDS.len() + 1..].iter().flat_map(|group| {
        let mut marks: Vec<Mark> = group.edges().collect();
        whole_days(group, &mut marks);
        widening(group, &mut marks);
        marks
    });
    marks.extend(shown.map(|mark| mark.with(Some("shown"))));
    marks
}

pub fn past_days(seen: &[Seen]) -> Value {
    let of = |group: &Group<'_>| {
        let days = group.days.iter().filter_map(|day| day.past_days);
        let days: Vec<[usize; 2]> = days.collect();
        let each = [0, 1].map(|of| {
            let mut counts: Vec<usize> = days.iter().map(|day| day[of]).collect();
            counts.sort_unstable();
            json!({"middle": counts.get(counts.len() / 2), "least": counts.first()})
        });
        let [index, smile] = each;
        let fewest = |of: fn(&Seen) -> f64| {
            let fewest = group.days.iter().map(|day| of(day));
            let mut fewest: Vec<f64> = fewest.filter(|days| days.is_finite()).collect();
            fewest.sort_by(f64::total_cmp);
            json!({"middle": fewest.get(fewest.len() / 2), "least": fewest.first()})
        };
        let told = json!({
            "index": index,
            "smile": smile,
            "different_days_drawn": fewest(|day| day.fewest_days),
            "different_smiles_drawn": fewest(|day| day.fewest_smile_days),
        });
        (group.name, told)
    };
    let groups = groups(seen);
    let named = groups[THIRDS.len() + 1..].iter().map(of);
    json!(named.collect::<BTreeMap<&str, Value>>())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub passes: bool,
    pub missing: Vec<String>,
    pub failed: Vec<String>,
    pub watched: Vec<String>,
}

fn asked_for() -> Vec<(&'static str, String)> {
    let ends = || ENDS.iter().skip(FROM_AN_HOUR).map(|(name, _)| *name);
    let named = |mark: &'static str| ends().map(move |end| (mark, end.to_string()));
    let mut asked: Vec<(&str, String)> = ["B1", "B2", "B7"].into_iter().flat_map(named).collect();
    for (end, _) in ENDS {
        asked.extend(SIDES.map(|(side, _)| ("B3", format!("{side} at {end}"))));
    }
    asked.push(("B4", FAST.to_string()));
    for end in ends() {
        let rivals = RIVALS.iter().take(JUDGING_RIVALS);
        asked.extend(rivals.map(|rival| ("B5", format!("{end} beside {rival}"))));
    }
    for part in WHOLE {
        asked.extend(SIDES.map(|(side, _)| ("B6", format!("{part} {side}"))));
    }
    asked.extend((1..=HALF_HOURS).map(|half| ("B8", clock_of(half))));
    asked.push(("B9", PINNED.to_string()));
    asked.push(("B10", TURNED.to_string()));
    asked
}

pub fn marks_asked() -> String {
    let levels = [BY_LUCK, EVERY_TIME, MOST_TIMES, TURNS, WITHIN_A_TENTH];
    let closes_by = EXPIRY_DAY_CLOSES_BY;
    format!("{:?} {levels:?} {AFTER_WITHIN:?} {closes_by}", asked_for())
}

pub fn gate(marks: &[Mark]) -> Gate {
    let (mut missing, mut failed, mut watched) = (Vec::new(), Vec::new(), Vec::new());
    for (mark, what) in asked_for() {
        let mut found = marks.iter();
        let name = format!("{mark} {what}");
        match found.find(|held| (held.mark, &held.what, held.group) == (mark, &what, ALL_DAYS)) {
            Some(held) if held.is_to_watch() => watched.push(name),
            Some(held) if held.passes => {}
            Some(held) if held.days > 0 => failed.push(name),
            _ => missing.push(name),
        }
    }
    Gate {
        passes: missing.is_empty() && failed.is_empty(),
        missing,
        failed,
        watched,
    }
}

pub fn groups_without_a_day(seen: &[Seen]) -> Vec<&'static str> {
    let groups = groups(seen).into_iter();
    let empty = groups.filter(|group| group.days.is_empty());
    empty.map(|group| group.name).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ranges.rs"]
pub(crate) mod tests;
