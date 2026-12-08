use super::expressions::Condition;
use super::levels::ONE;
use super::strategy::Strategy;
use crate::candles::path_day::POINT_SECONDS;
use crate::expr::{Operand, OperandClock, Relation};
use crate::sim::between::Between;
use crate::sim::quote::{Instrument, Quotes};
use crate::view::{Holds, View};

const MINUTE: u64 = 60;

fn crosses(relation: Relation) -> bool {
    !matches!(relation, Relation::Equal | Relation::NotEqual)
}

fn series(operand: &Operand) -> bool {
    let clocked = matches!(operand.clock, OperandClock::Second | OperandClock::Bars(_));
    operand.is_numeric() && clocked
}

impl Condition {
    fn gap(&self) -> Option<f64> {
        let root = self.evaluator.root();
        let part = self.compared.iter().find(|part| part.slot == root)?;
        if !crosses(part.relation) || !series(&part.left) || !series(&part.right) {
            return None;
        }
        let left = self.evaluator.value(part.left.slot).number()?;
        let right = self.evaluator.value(part.right.slot).number()?;
        Some(left - right)
    }

    pub(super) fn crossing(&mut self, second: u64, fired: bool) -> Option<Between> {
        let now = self.gap();
        let before = self
            .last_gap
            .filter(|(at, _)| at + POINT_SECONDS == second)
            .map(|(_, gap)| gap);
        self.last_gap = now.map(|gap| (second, gap));
        let from = second.checked_sub(POINT_SECONDS)?;
        Between::crossing(from, before?, now?).filter(|_| fired)
    }
}

impl Strategy<'_> {
    pub(super) fn level_crossing<D: Holds>(
        &self,
        view: &View<'_, D>,
        instrument: &Instrument,
        second: u64,
        level: Option<i128>,
    ) -> Option<Between> {
        let opens = second % MINUTE == POINT_SECONDS;
        if !self.candle_frames || opens {
            return None;
        }
        let level = level? as f64 / ONE as f64;
        let from = second.checked_sub(POINT_SECONDS)?;
        let before = Quotes::at(view, instrument, from)?.ltp? as f64;
        let now = Quotes::at(view, instrument, second)?.ltp? as f64;
        Between::crossing(from, before - level, now - level)
    }
}
