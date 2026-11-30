use super::day::DayRun;
use super::level_defs::{Defs, defs_of};
pub use super::level_defs::{LevelChart, LevelClock, LevelDef, LevelRole, LevelUnit};
use super::level_reads::{LineRead, StepRead};
use crate::sim::day::Mark;
use crate::spec::document::Document;
use crate::spec::in_force::InForce;
use crate::spec::in_force_lines::Comparisons;
pub use crate::spec::in_force_lines::LevelMark;
use crate::view::Holds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelStep {
    pub second: u64,
    pub key: usize,
    pub value: Option<i128>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelsSince {
    pub defs: Option<Vec<LevelDef>>,
    pub seconds: Vec<u64>,
    pub lines: Vec<(usize, Vec<Option<f64>>)>,
    pub steps: Vec<LevelStep>,
    pub marks: Vec<(u64, LevelMark)>,
}

const PAISE_STEP: f64 = 1.0;
const NUMBER_STEP: f64 = 0.01;
const FRACTION_STEP: f64 = 0.0001;

#[derive(Debug, Clone)]
struct Line {
    key: usize,
    read: LineRead,
    clock: LevelClock,
    values: Vec<Option<f64>>,
    kept: Option<f64>,
    step: f64,
}

fn step_of(unit: LevelUnit) -> f64 {
    match unit {
        LevelUnit::Paise => PAISE_STEP,
        LevelUnit::Fraction => FRACTION_STEP,
        LevelUnit::Number | LevelUnit::Bool => NUMBER_STEP,
    }
}

fn changed(kept: Option<f64>, value: f64) -> bool {
    kept.is_none_or(|kept| kept != value)
}

#[derive(Debug, Clone)]
pub struct LevelBook {
    defs: Vec<LevelDef>,
    reads: Vec<(usize, StepRead)>,
    last: Vec<Option<i128>>,
    steps: Vec<LevelStep>,
    seconds: Vec<u64>,
    lines: Vec<Line>,
    marks: Vec<(u64, LevelMark)>,
    taken: (usize, usize, usize),
    defs_sent: bool,
}

impl LevelBook {
    pub fn open(document: &Document, comparisons: &Comparisons) -> Self {
        let Defs { defs, steps, lines } = defs_of(document, comparisons);
        Self {
            last: vec![None; defs.len()],
            reads: steps,
            steps: Vec::new(),
            seconds: Vec::new(),
            lines: lines
                .into_iter()
                .map(|(key, read, clock)| Line {
                    step: step_of(defs[key].unit),
                    key,
                    read,
                    clock,
                    values: Vec::new(),
                    kept: None,
                })
                .collect(),
            marks: Vec::new(),
            taken: (0, 0, 0),
            defs_sent: false,
            defs,
        }
    }

    pub fn defs(&self) -> &[LevelDef] {
        &self.defs
    }

    pub fn record(&mut self, second: u64, found: &InForce) {
        for (key, read) in &self.reads {
            let value = read.of(found);
            if value != self.last[*key] {
                self.last[*key] = value;
                self.steps.push(LevelStep {
                    second,
                    key: *key,
                    value,
                });
            }
        }
        let first = self.seconds.is_empty();
        for line in &mut self.lines {
            let mut sample = line.read.of(found);
            sample.value = sample.value.filter(|value| value.is_finite());
            if line.clock == LevelClock::Changes {
                sample.value = sample
                    .value
                    .map(|value| (value / line.step).round() * line.step);
            }
            let kept = match (line.clock, sample.value) {
                (LevelClock::Constant, _) => first,
                (LevelClock::Bars, _) => sample.sampled,
                (LevelClock::Changes, Some(value)) => sample.sampled && changed(line.kept, value),
                (LevelClock::Changes, None) => false,
                (LevelClock::Second | LevelClock::Step, _) => true,
            };
            let value = sample.value.filter(|_| kept);
            if line.clock == LevelClock::Changes && value.is_some() {
                line.kept = value;
            }
            line.values.push(value);
        }
        self.seconds.push(second);
        let marks = found.marks.iter().cloned();
        self.marks.extend(marks.map(|mark| (second, mark)));
    }

    pub fn take(&mut self) -> LevelsSince {
        let (seconds, steps, marks) = self.taken;
        self.taken = (self.seconds.len(), self.steps.len(), self.marks.len());
        let defs = (!self.defs_sent).then(|| self.defs.clone());
        self.defs_sent = true;
        let lines = self.lines.iter();
        LevelsSince {
            defs,
            seconds: self.seconds[seconds..].to_vec(),
            lines: lines
                .map(|line| (line.key, line.values[seconds..].to_vec()))
                .collect(),
            steps: self.steps[steps..].to_vec(),
            marks: self.marks[marks..].to_vec(),
        }
    }
}

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn record_levels(&mut self) {
        let comparisons = self.strategy.comparisons();
        let document = self.strategy.rules_document();
        self.levels = Some(LevelBook::open(document, &comparisons));
    }

    pub fn take_levels(&mut self) -> Option<LevelsSince> {
        self.levels.as_mut().map(LevelBook::take)
    }

    pub(super) fn keep_levels(&mut self, second: u64, mark: &Mark) {
        let Some(book) = self.levels.as_mut() else {
            return;
        };
        let ltp_mtm = mark
            .realised
            .zip(mark.unrealised)
            .and_then(|(realised, unrealised)| realised.checked_add(unrealised));
        if let Some(found) = self.strategy.in_force(&self.sim, second, ltp_mtm) {
            book.record(second, &found);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/level_book.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/level_lines.rs"]
mod line_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/level_rungs.rs"]
mod rung_tests;
