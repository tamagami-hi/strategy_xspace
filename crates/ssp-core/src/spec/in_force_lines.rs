use super::breakout::triggers;
use super::document::{BreakoutKind, BreakoutSide, Entry};
use super::expressions::Condition;
use super::levels::ONE;
use super::strategy::{EntrySeconds, Strategy};
use crate::expr::{Above, Compared, Value};
use crate::sim::book::Sim;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sample {
    pub value: Option<f64>,
    pub sampled: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartInForce {
    pub left: Sample,
    pub right: Sample,
    pub left_rungs: Vec<Sample>,
    pub right_rungs: Vec<Sample>,
    pub holds: Option<bool>,
    pub live: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RangeInForce {
    pub high: Option<i128>,
    pub low: Option<i128>,
    pub high_trigger: Option<i128>,
    pub low_trigger: Option<i128>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelMark {
    Entry { side: usize, legs: Vec<usize> },
    Spent { side: usize, why: &'static str },
    Exit { index: usize },
    Breakout { high: bool },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConditionsInForce {
    pub entries: Vec<Vec<PartInForce>>,
    pub exits: Vec<Vec<PartInForce>>,
    pub momentum: Option<(i64, i64)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparisons {
    pub entries: Vec<Vec<Compared>>,
    pub exits: Vec<Vec<Compared>>,
    pub exit_owners: Vec<Option<usize>>,
}

fn parts(condition: &Condition, counts: bool) -> Vec<PartInForce> {
    let evaluator = &condition.evaluator;
    let sample = |slot: usize| Sample {
        value: evaluator.value(slot).number(),
        sampled: evaluator.sampled(slot),
    };
    let is_live = |part: &Compared| {
        part.above.iter().all(|step| match step {
            Above::And(other) => evaluator.value(*other).is_true(),
            Above::Or(other) => !evaluator.value(*other).is_true(),
            Above::Not => true,
        })
    };
    let compared = condition.compared.iter();
    compared
        .map(|part| PartInForce {
            left: sample(part.left.slot),
            right: sample(part.right.slot),
            left_rungs: part
                .left
                .rungs
                .iter()
                .map(|rung| sample(rung.slot))
                .collect(),
            right_rungs: part
                .right
                .rungs
                .iter()
                .map(|rung| sample(rung.slot))
                .collect(),
            holds: match evaluator.value(part.slot) {
                Value::Bool(holds) => Some(*holds),
                _ => None,
            },
            live: counts && is_live(part),
        })
        .collect()
}

fn paise(price: i64) -> i128 {
    i128::from(price) * ONE
}

impl Strategy<'_> {
    pub fn comparisons(&self) -> Comparisons {
        let Some(expressions) = self.expressions() else {
            return Comparisons::default();
        };
        let listed = |conditions: &[Condition]| {
            let each = conditions.iter();
            each.map(|condition| condition.compared.clone()).collect()
        };
        Comparisons {
            entries: listed(&expressions.entries),
            exits: listed(&expressions.exits),
            exit_owners: expressions.exit_owners.clone(),
        }
    }

    fn most_entries(&self) -> Option<u32> {
        match &self.rules.document.entry {
            Entry::Condition { max_entries, .. } | Entry::ConditionSides { max_entries, .. } => {
                max_entries.literal()
            }
            _ => None,
        }
    }

    fn inside_entries(&self, second: u64) -> bool {
        match self.entry {
            EntrySeconds::Between(start, end) => (start..=end).contains(&second),
            EntrySeconds::At(at) => second == at,
        }
    }

    fn entry_counts(&self, sim: &Sim<'_>, second: u64, side: usize) -> bool {
        let left = self
            .most_entries()
            .is_some_and(|most| self.condition_day.entries < most);
        let acting = self.aside.is_none() && !self.closed_all;
        let room = self.side_room(side);
        acting
            && left
            && room
            && self.inside_entries(second)
            && self.flat(sim, &self.opened_by(side))
    }

    fn spent_why(&self, sim: &Sim<'_>, second: u64, side: usize) -> &'static str {
        let per_side = self.per_side();
        let opening = self.opened_by(side);
        let busy = |leg: usize| {
            let id = leg as u16;
            let held = sim.position(id).is_some() || sim.has_pending(id);
            let handed_over = per_side && !opening.contains(&leg) && sim.is_closing(id);
            held && !handed_over
        };
        let legs = self.rules.document.every_leg().count();
        let capped = self
            .most_entries()
            .is_none_or(|most| self.condition_day.entries >= most);
        if !self.inside_entries(second) {
            "outside_range"
        } else if self.condition_day.has_ended(side) {
            "book_ended"
        } else if capped || !self.side_room(side) {
            "max_entries"
        } else if (0..legs).any(busy) {
            "leg_open"
        } else if !self.flat(sim, &self.opened_by(side)) {
            "armed"
        } else {
            "not_entered"
        }
    }

    pub(super) fn conditions_in_force(&self, sim: &Sim<'_>, second: u64) -> ConditionsInForce {
        let momentum = self
            .condition_day
            .momentum
            .filter(|(at, ..)| *at == second)
            .map(|(_, combined, trigger)| (combined, trigger));
        let Some(expressions) = self.expressions() else {
            return ConditionsInForce {
                momentum,
                ..ConditionsInForce::default()
            };
        };
        let holding = !sim.positions().is_empty();
        let acts = |owner: Option<usize>| match owner {
            None => holding,
            Some(side) => self.condition_day.side == Some(side) && self.book_open(sim),
        };
        let entries = expressions.entries.iter().enumerate();
        let exits = expressions.exits.iter().enumerate();
        let owner = |index: usize| expressions.exit_owners.get(index).copied().flatten();
        ConditionsInForce {
            entries: entries
                .map(|(side, entry)| parts(entry, self.entry_counts(sim, second, side)))
                .collect(),
            exits: exits
                .map(|(index, exit)| parts(exit, acts(owner(index))))
                .collect(),
            momentum,
        }
    }

    pub(super) fn range_in_force(&self, second: u64) -> RangeInForce {
        let Entry::RangeBreakout(rule) = &self.rules.document.entry else {
            return RangeInForce::default();
        };
        let until = match self.entry {
            EntrySeconds::Between(_, end) => end,
            EntrySeconds::At(at) => at,
        };
        let intraday = rule.kind == BreakoutKind::Intraday;
        let begun = self
            .second_of(&rule.range_start)
            .is_some_and(|start| second >= start);
        if self.breakout.has_fired().is_some() || second > until || (intraday && !begun) {
            return RangeInForce::default();
        }
        let Some((high, low)) = self.range(rule) else {
            return RangeInForce::default();
        };
        let drawn = !intraday
            || self
                .second_of(&rule.range_end)
                .is_some_and(|end| second >= end);
        let found = triggers(rule, high, low).filter(|_| drawn);
        RangeInForce {
            high: Some(paise(high)),
            low: Some(paise(low)),
            high_trigger: found
                .filter(|_| rule.breakout != BreakoutSide::Low)
                .map(|(up, _)| up),
            low_trigger: found
                .filter(|_| rule.breakout != BreakoutSide::High)
                .map(|(_, down)| down),
        }
    }

    pub(super) fn marks_at(&self, sim: &Sim<'_>, second: u64) -> Vec<LevelMark> {
        let stamp = (second * 1000) as i64;
        let now = self
            .events
            .iter()
            .rev()
            .take_while(|event| event.ts == stamp);
        let kinds: Vec<&str> = now.map(|event| event.kind.as_str()).collect();
        let mut marks = Vec::new();
        let entered = self.condition_day.entered(second);
        for side in self.condition_day.rising() {
            marks.push(if entered == Some(side) {
                LevelMark::Entry {
                    side,
                    legs: self.opened_by(side),
                }
            } else {
                LevelMark::Spent {
                    side,
                    why: self.spent_why(sim, second, side),
                }
            });
        }
        if let Some(index) = self
            .condition_day
            .exit
            .filter(|_| kinds.contains(&"exit_condition"))
        {
            marks.push(LevelMark::Exit { index });
        }
        if let Some(high) = self
            .breakout
            .has_fired()
            .filter(|_| kinds.contains(&"breakout"))
        {
            marks.push(LevelMark::Breakout { high });
        }
        marks
    }
}
