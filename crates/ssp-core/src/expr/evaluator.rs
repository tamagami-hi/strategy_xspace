use super::ast::{Comparison, Logic};
use super::compared::{Compared, Relation};
use super::cross::CrossFired;
use super::market::{Bar, Market};
use super::op::{Clock, Frame, Op, Slot};
use super::value::{self, Value};

#[derive(Debug, Clone)]
struct FeedPlan {
    slots: Vec<usize>,
    taken: usize,
}

#[derive(Debug, Clone)]
struct Paced {
    slot: usize,
    inputs: Vec<usize>,
}

impl Paced {
    fn of(slot: usize, op: &Op) -> Self {
        let inputs = match op {
            Op::Crosses(_) => Vec::new(),
            other => other.inputs(),
        };
        Self { slot, inputs }
    }
}

#[derive(Debug, Clone)]
pub struct Evaluator {
    initial: Vec<Slot>,
    slots: Vec<Slot>,
    values: Vec<Value>,
    fresh: Vec<bool>,
    root: usize,
    scalars: Vec<usize>,
    seconds: Vec<Paced>,
    daily: Vec<usize>,
    feeds: Vec<FeedPlan>,
    fired: Vec<CrossFired>,
}

impl Evaluator {
    pub(super) fn new(slots: &[Slot], feed_count: usize, root: usize) -> Self {
        let on = |clock: Clock| -> Vec<usize> {
            (0..slots.len())
                .filter(|index| slots[*index].clock == clock)
                .collect()
        };
        let feeds = (0..feed_count)
            .map(|feed| FeedPlan {
                slots: on(Clock::Feed(feed)),
                taken: 0,
            })
            .collect();
        let daily = (0..slots.len())
            .filter(|index| {
                let across =
                    matches!(&slots[*index].op, Op::Crosses(cross) if cross.across_sessions);
                (slots[*index].clock == Clock::Second && !across)
                    || slots[*index].op.is_session_bound()
            })
            .collect();
        let mut evaluator = Self {
            initial: slots.to_vec(),
            slots: slots.to_vec(),
            values: vec![Value::Unknown; slots.len()],
            fresh: vec![false; slots.len()],
            root,
            scalars: on(Clock::Scalar),
            seconds: on(Clock::Second)
                .into_iter()
                .map(|slot| Paced::of(slot, &slots[slot].op))
                .collect(),
            daily,
            feeds,
            fired: Vec::new(),
        };
        for index in on(Clock::Constant) {
            evaluator.run(index, None, None, 0);
        }
        evaluator
    }

    fn run(&mut self, index: usize, market: Option<&dyn Market>, bar: Option<&Bar>, second: u64) {
        let frame = Frame {
            values: &self.values,
            fresh: &self.fresh,
            market,
            bar,
            second,
        };
        let value = self.slots[index].op.run(&frame);
        self.values[index] = value;
    }

    fn sample(
        &mut self,
        index: usize,
        market: Option<&dyn Market>,
        bar: Option<&Bar>,
        second: u64,
    ) {
        self.run(index, market, bar, second);
        self.fresh[index] = true;
        if let (Some(_), Op::Crosses(cross)) = (market, &self.slots[index].op)
            && let Some(fired) = cross.fired
        {
            self.fired.push(fired);
        }
    }

    pub fn take_fired(&mut self) -> Vec<CrossFired> {
        std::mem::take(&mut self.fired)
    }

    fn tick(&mut self, feed: usize, market: Option<&dyn Market>, bar: &Bar) {
        for position in 0..self.feeds[feed].slots.len() {
            let index = self.feeds[feed].slots[position];
            if market.is_some() || !self.slots[index].op.is_session_bound() {
                self.sample(index, market, Some(bar), bar.end);
            }
        }
    }

    pub fn value(&self, slot: usize) -> &Value {
        &self.values[slot]
    }

    pub fn root(&self) -> usize {
        self.root
    }

    pub fn settled(&self, parts: &[Compared]) -> Value {
        self.settled_at(self.root, parts)
    }

    fn settled_at(&self, slot: usize, parts: &[Compared]) -> Value {
        match &self.slots[slot].op {
            Op::Logic(Logic::And, left, right) => value::and(
                &self.settled_at(*left, parts),
                &self.settled_at(*right, parts),
            ),
            Op::Logic(Logic::Or, left, right) => value::or(
                &self.settled_at(*left, parts),
                &self.settled_at(*right, parts),
            ),
            Op::Not(inner) => value::not(&self.settled_at(*inner, parts)),
            _ => self.side_of(slot, parts),
        }
    }

    fn side_of(&self, slot: usize, parts: &[Compared]) -> Value {
        let crossed = parts.iter().find(|part| part.slot == slot);
        let side = crossed.and_then(|part| match part.relation {
            Relation::CrossesAbove => Some((Comparison::Greater, part)),
            Relation::CrossesBelow => Some((Comparison::Less, part)),
            _ => None,
        });
        match side {
            Some((side, part)) => value::compare(
                side,
                &self.values[part.left.slot],
                &self.values[part.right.slot],
            ),
            None => self.values[slot].clone(),
        }
    }

    pub fn sampled(&self, slot: usize) -> bool {
        self.fresh[slot]
    }

    pub fn start_day(&mut self) {
        for position in 0..self.daily.len() {
            let index = self.daily[position];
            self.slots[index] = self.initial[index].clone();
            self.values[index] = Value::Unknown;
        }
        for feed in &mut self.feeds {
            feed.taken = 0;
        }
        self.fired.clear();
    }

    pub fn warm_up(&mut self, feed: usize, bars: &[Bar]) {
        for index in &self.scalars {
            self.values[*index] = Value::Unknown;
        }
        for bar in bars {
            self.tick(feed, None, bar);
        }
    }

    pub fn seed(&mut self, feed: usize, bars: &[Bar]) {
        for position in 0..self.feeds[feed].slots.len() {
            let index = self.feeds[feed].slots[position];
            self.slots[index] = self.initial[index].clone();
            self.values[index] = Value::Unknown;
        }
        for bar in bars {
            self.tick(feed, None, bar);
        }
    }

    pub fn step(&mut self, market: &dyn Market, second: u64) -> Value {
        self.fresh.fill(false);
        for position in 0..self.scalars.len() {
            self.run(self.scalars[position], Some(market), None, second);
        }
        for feed in 0..self.feeds.len() {
            while let Some(bar) = market.closed_bar(feed, self.feeds[feed].taken) {
                self.feeds[feed].taken += 1;
                self.tick(feed, Some(market), &bar);
            }
        }
        for position in 0..self.seconds.len() {
            let paced = &self.seconds[position];
            let fresh = &self.fresh;
            let moves = paced.inputs.is_empty() || paced.inputs.iter().any(|input| fresh[*input]);
            let slot = paced.slot;
            if moves {
                self.sample(slot, Some(market), None, second);
            }
        }
        self.values[self.root].clone()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/evaluator.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/evaluator_clocks.rs"]
mod clock_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/evaluator_samples.rs"]
mod sample_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/evaluator_feeds.rs"]
mod feed_tests;
