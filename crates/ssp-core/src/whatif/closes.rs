use crate::whatif::judging::Answered;
use crate::whatif::parts::Parts;
use crate::whatif::paths_report::clock;
use crate::whatif::seen::Seen;
use std::collections::BTreeSet;

pub const CLOSES_FILE: &str = "closes.csv";
pub const LEVELS: [usize; 9] = [1, 5, 10, 25, 50, 75, 90, 95, 99];
const OUTER: usize = 5;
const HUNDRED: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct Closes {
    pub index: f64,
    pub levels: [f64; LEVELS.len()],
    pub mean: f64,
    pub beyond: [f64; 2],
    pub below_the_start: f64,
    pub days_beyond: [usize; 2],
}

fn mean(of: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = of.len() as f64;
    of.sum::<f64>() / count
}

impl Closes {
    pub fn of(index: f64, moved: &[f64], taken: &[u32]) -> Self {
        let mut order: Vec<usize> = (0..moved.len()).collect();
        order.sort_by(|one, other| moved[*one].total_cmp(&moved[*other]));
        let count = order.len();
        let place = |part: usize| (count * part / HUNDRED).max(1);
        let level = |level: usize| match level * 2 <= HUNDRED {
            true => moved[order[place(level) - 1]],
            false => moved[order[count - place(HUNDRED - level)]],
        };
        let outer = place(OUTER);
        let sides = [&order[..outer], &order[count - outer..]];
        let days = |side: &[usize]| {
            let days = side.iter().filter_map(|path| taken.get(*path));
            days.collect::<BTreeSet<_>>().len()
        };
        let below = moved.iter().filter(|moved| **moved < 0.0).count();
        Self {
            index,
            levels: LEVELS.map(level),
            mean: mean(moved.iter().copied()),
            beyond: sides.map(|side| mean(side.iter().map(|path| moved[*path]))),
            below_the_start: below as f64 / count as f64,
            days_beyond: sides.map(days),
        }
    }
}

const HEAD: [&str; 11] = [
    "date",
    "start",
    "days_left",
    "index",
    "india_vix",
    "opening_gap",
    "size_so_far",
    "minutes",
    "usual",
    "real",
    "halted",
];
const AFTER: [&str; 6] = [
    "mean",
    "beyond_lower_5",
    "beyond_upper_5",
    "below_the_start",
    "days_beyond_lower_5",
    "days_beyond_upper_5",
];

fn head() -> String {
    let levels = LEVELS.map(|level| format!("p{level}"));
    [HEAD.join(","), levels.join(","), AFTER.join(",")].join(",")
}

fn told(values: &[f64]) -> String {
    let values: Vec<String> = values.iter().map(|value| format!("{value:.6}")).collect();
    values.join(",")
}

fn line(seen: &Seen) -> Option<String> {
    let (closes, end) = (&seen.closes, seen.ends.last()?.as_ref()?);
    let kind = seen.kind.map(|kind| [kind.gap, kind.so_far]);
    let [gap, so_far] = kind.unwrap_or([f64::NAN; 2]);
    let [lower, upper] = closes.beyond;
    let fields = [
        seen.date.to_string(),
        clock(seen.start),
        seen.days_left.to_string(),
        format!("{:.2}", closes.index),
        told(&[seen.vix, gap, so_far]),
        end.minutes.to_string(),
        told(&[end.usual, end.real]),
        seen.ended.is_some().to_string(),
        told(&closes.levels),
        told(&[closes.mean, lower, upper, closes.below_the_start]),
        closes.days_beyond.map(|days| days.to_string()).join(","),
    ];
    Some(fields.join(","))
}

pub fn closes_csv(found: &[Answered<Parts>]) -> Option<String> {
    let seen = found.iter().filter_map(|day| day.found.as_ref().ok());
    let mut seen: Vec<&Seen> = seen.filter_map(|parts| parts.seen.as_ref()).collect();
    seen.sort_by_key(|day| (day.date, day.start));
    let lines: Vec<String> = seen.into_iter().filter_map(line).collect();
    (!lines.is_empty()).then(|| format!("{}\n{}\n", head(), lines.join("\n")))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/closes.rs"]
mod tests;
