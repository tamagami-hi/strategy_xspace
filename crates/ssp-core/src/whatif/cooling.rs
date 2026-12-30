use crate::whatif::cloud::Columns;
use crate::whatif::fades::TILT;
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::known::Known;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{EVERY_TIME, FIVE_IN_100, Mark, SIDES, alike, counts};
use crate::whatif::paths::Paths;
use crate::whatif::smiles::{Smiles, Stood};
use crate::whatif::turns::{HARD_LEG, largest_leg, turns_until};
use crate::whatif::ways::logs;
use serde_json::{Value, json};
use time::Date;

pub const HOUR: usize = 60;
const BY: usize = 300;
const BY_ON_EXPIRY_DAY: usize = 285;
const LEAST_PATHS: usize = 100;
const A_QUARTER: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AfterLeg {
    pub real: f64,
    pub alike: usize,
    pub stands: Option<Stands>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CooledSeen {
    pub date: Date,
    pub days_left: usize,
    pub ways: [Option<AfterLeg>; Way::ALL.len()],
    pub joined: [(f64, f64, f64); 2],
}

pub(super) struct Legs<'a, D> {
    start: &'a Start<'a, D>,
    usual: f64,
    until: usize,
}

impl<D> Legs<'_, D> {
    fn latest(&self) -> usize {
        match self.start.known.day().days_left {
            0 => BY_ON_EXPIRY_DAY - 1,
            _ => BY,
        }
    }

    fn turn(&self, logs: &[f64], way: Way) -> Option<usize> {
        let to = logs.len().min(self.until - self.start.paths.from + 1);
        let leg = largest_leg(&logs[..to], way)?;
        let turned = self.start.paths.from + leg.turn;
        let counts = leg.size >= HARD_LEG * self.usual && turned <= self.latest();
        (counts && leg.turn + HOUR < logs.len()).then_some(leg.turn)
    }

    fn cooled(&self, logs: &[f64], turn: usize, [then, now]: [Stood; 2]) -> Option<f64> {
        let at = self.start.paths.from + turn;
        let movement = logs[turn + HOUR] - logs[turn];
        let evening = self.start.known.evening().vix;
        let way = Way::of(0.0, movement);
        let behind = self.start.behind;
        let told = behind.told_at((at, at + HOUR), way, self.start.dialled, evening)?;
        let cooled = (now.height / told.height(then.height, then.tilt, movement)).ln();
        cooled.is_finite().then_some(cooled)
    }
}

impl<'a, D> Legs<'a, D> {
    pub(super) fn of(start: &'a Start<'a, D>) -> Option<Self> {
        let (until, usual) = turns_until(start.known, start.behind, start.paths.from).ok()?;
        Some(Self {
            start,
            usual,
            until,
        })
    }

    pub(super) fn on_a_path(
        &self,
        (paths, path): (&Paths, usize),
        logs: &[f64],
        way: Way,
    ) -> Option<(usize, f64)> {
        let turn = self.turn(logs, way)?;
        let tilt = self.start.known.cut().tilt;
        let stood = [turn, turn + HOUR].map(|at| Stood {
            height: f64::from(paths.height(at)[path]),
            tilt: tilt + paths.small(path, at)[TILT],
        });
        Some((turn, self.cooled(logs, turn, stood)?))
    }

    pub(super) fn on_the_real_day(&self, smiles: &Smiles) -> [Option<f64>; Way::ALL.len()] {
        let logs = logs(&self.start.way.column(), 0);
        Way::ALL.map(|way| {
            let turn = self.turn(&logs, way)?;
            let at = self.start.paths.from + turn;
            let [then, now] = [at, at + HOUR].map(|at| smiles.minutes.get(at).copied().flatten());
            self.cooled(&logs, turn, [then?, now?])
        })
    }

    fn drawn(&self) -> Drawn {
        let paths = self.start.paths;
        let spots: Columns<'_> = paths.spots();
        let each: Vec<Vec<f64>> = (0..paths.count).map(|path| logs(&spots, path)).collect();
        let joins = || paths.runs.iter().skip(1).map(|run| run.run.from);
        let mut joined = [(0.0, 0.0, 0.0); 2];
        let ways = Way::ALL.map(|way| {
            let mut alike = Vec::new();
            for (path, logs) in each.iter().enumerate() {
                let Some((turn, cooled)) = self.on_a_path((paths, path), logs, way) else {
                    continue;
                };
                let at = paths.from + turn;
                let has_a_join = joins().any(|join| at < join && join < at + HOUR);
                let (sum, squares, count) = &mut joined[usize::from(has_a_join)];
                *sum += cooled;
                *squares += cooled * cooled;
                *count += 1.0;
                alike.push(cooled);
            }
            alike
        });
        Drawn { ways, joined }
    }
}

struct Drawn {
    ways: [Vec<f64>; Way::ALL.len()],
    joined: [(f64, f64, f64); 2],
}

impl Drawn {
    fn beside(&self, known: &Known, real: [Option<f64>; Way::ALL.len()]) -> CooledSeen {
        let ways = std::array::from_fn(|way| {
            let (real, alike) = (real[way]?, &self.ways[way]);
            let stands = || Stands::among(alike.iter().copied(), real);
            Some(AfterLeg {
                real,
                alike: alike.len(),
                stands: (alike.len() >= LEAST_PATHS).then(stands),
            })
        });
        CooledSeen {
            date: known.date(),
            days_left: known.day().days_left,
            ways,
            joined: self.joined,
        }
    }
}

pub fn cooled_seen<D>(start: &Start<'_, D>, smiles: &Smiles) -> Option<CooledSeen> {
    let legs = Legs::of(start)?;
    let real = legs.on_the_real_day(smiles);
    Some(legs.drawn().beside(start.known, real))
}

pub fn cooled_against<D>(start: &Start<'_, D>, truths: &Paths) -> Option<Vec<CooledSeen>> {
    let legs = Legs::of(start)?;
    let (drawn, spots) = (legs.drawn(), truths.spots());
    let beside = |path: usize| {
        let logs = logs(&spots, path);
        let real = Way::ALL.map(|way| Some(legs.on_a_path((truths, path), &logs, way)?.1));
        drawn.beside(start.known, real)
    };
    Some((0..truths.count).map(beside).collect())
}

pub fn cooling_marks(seen: &[CooledSeen]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (at, group) in ["after_a_fall", "after_a_rise"].into_iter().enumerate() {
        let days = seen.iter().filter_map(|day| day.ways[at]?.stands);
        let days: Vec<Stands> = days.collect();
        if days.is_empty() {
            continue;
        }
        let edge = alike(days.len(), 1.0 / FIVE_IN_100 as f64, EVERY_TIME);
        for (side, is_outside) in SIDES {
            let outside = days.iter().filter(|day| is_outside(**day, FIVE_IN_100));
            let found = (outside.count() as f64, edge);
            marks.push(Mark::of(("B11", side, group), days.len(), found));
        }
        let within = days.iter().filter(|day| day.is_within(A_QUARTER));
        let half = counts(&vec![0.5; days.len()], EVERY_TIME);
        let found = (within.count() as f64, half);
        marks.push(Mark::of(
            ("B11", "within_the_half", group),
            days.len(),
            found,
        ));
    }
    marks
}

pub fn cooling_json(cooled: &[CooledSeen]) -> Value {
    let marks = cooling_marks(cooled);
    let spread = |joined: usize| {
        let sums = cooled.iter().map(|day| day.joined[joined]);
        let (sum, squares, count) = sums.fold((0.0, 0.0, 0.0), |all, one| {
            (all.0 + one.0, all.1 + one.1, all.2 + one.2)
        });
        let mean = sum / count;
        json!({"paths": count, "mean": mean, "spread": (squares / count - mean * mean).sqrt()})
    };
    let few = cooled.iter().flat_map(|day| day.ways).flatten();
    let few = few.filter(|leg| leg.stands.is_none()).count();
    json!({
        "days": cooled.len(),
        "too_few_paths": few,
        "holds": marks.len() == 6 && marks.iter().all(|mark| mark.passes),
        "marks": marks.iter().map(Mark::json).collect::<Vec<Value>>(),
        "paths_without_a_join_in_the_hour": spread(0),
        "paths_with_a_join_in_the_hour": spread(1),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/cooling.rs"]
mod tests;
