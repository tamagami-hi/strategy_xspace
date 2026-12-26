use crate::whatif::fades::{Read, SMALL};
use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::mark::Mark;
use crate::whatif::past::MARK_EVERY;
use crate::whatif::paths::growth_of;
use crate::whatif::smiles::Smiles;
use time::Date;

pub const AFTER: [(&str, Option<usize>); 4] = [
    ("15_minutes", Some(15)),
    ("60_minutes", Some(60)),
    ("120_minutes", Some(120)),
    ("close", None),
];
pub const MOVES: [&str; SMALL] = ["gap", "tilt", "bend"];
const LEFT: [&str; 3] = ["expiry_day", "1_day_left", "2_or_more_left"];
const WITHIN: f64 = 0.15;
const EVERY: usize = MARK_EVERY as usize;

#[derive(Debug, Clone, PartialEq)]
pub struct SmallSeen {
    pub date: Date,
    pub days_left: usize,
    pub squares: [[Option<[f64; 2]>; SMALL]; AFTER.len()],
}

pub fn small_seen<D>(start: &Start<'_, D>, smiles: &Smiles) -> Result<SmallSeen, NotKnown> {
    let (known, behind, paths) = (start.known, start.behind, start.paths);
    let growth = growth_of(known, behind, start.dialled, paths.from).ok_or(NotKnown::NoRule)?;
    let marks: Vec<Read> = behind.small_of(&smiles.small, growth.as_ref());
    let last = paths.minutes() - 1;
    let last = last - (paths.from + last) % EVERY;
    let read = |minute: usize| -> Option<&Read> {
        let at = paths.from + minute;
        marks.get(at / EVERY).filter(|_| at.is_multiple_of(EVERY))
    };
    let after = |minute: usize| -> [Option<[f64; 2]>; SMALL] {
        std::array::from_fn(|of| {
            let (now, then) = (read(0)?[of]?, read(minute)?[of]?);
            let drawn = 0..paths.count;
            let drawn = drawn.filter(|path| !paths.spot(minute)[*path].is_nan());
            let drawn = drawn.map(|path| paths.small(path, minute)[of].powi(2));
            let (sum, count) = drawn.fold((0.0, 0.0), |(sum, count), square| {
                (sum + square, count + 1.0)
            });
            (count > 0.0).then(|| [(then - now).powi(2), sum / count])
        })
    };
    Ok(SmallSeen {
        date: known.date(),
        days_left: known.day().days_left,
        squares: AFTER.map(|(_, minutes)| match minutes {
            None => after(last),
            Some(minutes) if minutes < last => after(minutes),
            Some(_) => [None; SMALL],
        }),
    })
}

pub fn small_marks(seen: &[SmallSeen]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (left, group) in LEFT.into_iter().enumerate() {
        for (after, (name, _)) in AFTER.iter().enumerate() {
            for (of, moves) in MOVES.iter().enumerate() {
                let days = seen.iter().filter(|day| day.days_left.min(2) == left);
                let days: Vec<[f64; 2]> = days.filter_map(|day| day.squares[after][of]).collect();
                if days.is_empty() {
                    continue;
                }
                let [real, paths] =
                    [0, 1].map(|side| days.iter().map(|day| day[side]).sum::<f64>().sqrt());
                let what = format!("{moves} after {name}");
                let allowed = [1.0 - WITHIN, 1.0 + WITHIN];
                let found = (paths / real, allowed);
                marks.push(Mark::of(("small", &what, group), days.len(), found));
            }
        }
    }
    marks
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/small_seen.rs"]
mod tests;
