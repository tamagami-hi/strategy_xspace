use crate::replay::book::Instrument;
use crate::replay::refusal::Refusal;
use serde_json::Value;
use ssp_core::results::fills::Side;
use std::collections::{HashMap, VecDeque};
use uuid::Uuid;

const MOST_KEPT: usize = u16::MAX as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ordered {
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
    pub second: Option<u64>,
}

struct Kept {
    ordered: Ordered,
    answer: Result<Value, Refusal>,
}

pub enum Seen {
    New,
    Repeated(Result<Value, Refusal>),
    Reused,
}

#[derive(Default)]
pub struct KeyedOrders {
    kept: HashMap<Uuid, Kept>,
    keys: VecDeque<Uuid>,
}

impl KeyedOrders {
    pub fn seen(&self, key: Uuid, ordered: &Ordered) -> Seen {
        match self.kept.get(&key) {
            None => Seen::New,
            Some(kept) if kept.ordered == *ordered => Seen::Repeated(kept.answer.clone()),
            Some(_) => Seen::Reused,
        }
    }

    pub fn keep(&mut self, key: Uuid, ordered: Ordered, answer: &Result<Value, Refusal>) {
        if self.keys.len() == MOST_KEPT
            && let Some(oldest) = self.keys.pop_front()
        {
            self.kept.remove(&oldest);
        }
        let mut answer = answer.clone();
        if let Ok(Value::Object(fill)) = &mut answer {
            fill.remove("book");
        }
        self.keys.push_back(key);
        self.kept.insert(key, Kept { ordered, answer });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/keyed.rs"]
mod tests;
