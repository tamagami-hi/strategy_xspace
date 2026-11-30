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

#[derive(Debug, Clone)]
struct Line {
    key: usize,
    read: LineRead,
    clock: LevelClock,
    values: Vec<Option<f64>>,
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
            defs,
            reads: steps,
            steps: Vec::new(),
            seconds: Vec::new(),
            lines: lines
                .into_iter()
                .map(|(key, read, clock)| Line {
                    key,
                    read,
                    clock,
                    values: Vec::new(),
                })
                .collect(),
            marks: Vec::new(),
            taken: (0, 0, 0),
            defs_sent: false,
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
            let sample = line.read.of(found);
            let kept = match line.clock {
                LevelClock::Constant => first,
                LevelClock::Bars => sample.sampled,
                LevelClock::Second | LevelClock::Step => true,
            };
            line.values.push(sample.value.filter(|_| kept));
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
