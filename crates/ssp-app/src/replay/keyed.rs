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
    second: u64,
    fill: Value,
}

pub enum Seen {
    New,
    Repeated(Value),
    Hidden { filled: u64 },
    Reused,
}

#[derive(Default)]
pub struct KeyedOrders {
    kept: HashMap<Uuid, Kept>,
    keys: VecDeque<Uuid>,
}

impl KeyedOrders {
    pub fn seen(&self, key: Uuid, ordered: &Ordered, reached: u64) -> Seen {
        match self.kept.get(&key) {
            None => Seen::New,
            Some(kept) if kept.ordered != *ordered => Seen::Reused,
            Some(kept) if kept.second > reached => Seen::Hidden {
                filled: kept.second,
            },
            Some(kept) => Seen::Repeated(kept.fill.clone()),
        }
    }

    pub fn keep(
        &mut self,
        key: Uuid,
        ordered: Ordered,
        second: u64,
        answer: &Result<Value, Refusal>,
    ) {
        let Ok(answer) = answer else {
            return;
        };
        if self.keys.len() == MOST_KEPT
            && let Some(oldest) = self.keys.pop_front()
        {
            self.kept.remove(&oldest);
        }
        let mut fill = answer.clone();
        if let Value::Object(fields) = &mut fill {
            fields.remove("book");
        }
        self.keys.push_back(key);
        self.kept.insert(
            key,
            Kept {
                ordered,
                second,
                fill,
            },
        );
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/keyed.rs"]
mod tests;
