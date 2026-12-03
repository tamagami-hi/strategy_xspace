use crate::replay::grid::MILLIS;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default, Clone)]
pub struct History {
    fills: Vec<Value>,
    events: Vec<Value>,
    gaps: Vec<Value>,
    end: Option<Value>,
    sent: u64,
}

pub type SharedHistory = Arc<Mutex<History>>;

pub struct Kept {
    pub history: Value,
    pub end: Option<Value>,
    pub sent: u64,
}

fn held(history: &SharedHistory) -> MutexGuard<'_, History> {
    history.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn noted(history: &SharedHistory, event: &str, data: &Value) -> Option<u64> {
    let mut held = held(history);
    match event {
        "fill" => held.fills.push(data.clone()),
        "event" => held.events.push(data.clone()),
        "gap" => held.gaps.push(data.clone()),
        "end" => held.end = Some(data.clone()),
        _ => return None,
    }
    held.sent += 1;
    Some(held.sent)
}

fn until(rows: &mut Vec<Value>, stamp: &str, last_ms: u64) {
    rows.retain(|row| row[stamp].as_u64().is_some_and(|ts| ts <= last_ms));
}

pub fn rewound(history: &SharedHistory, second: u64) {
    let last_ms = second * MILLIS;
    let mut held = held(history);
    until(&mut held.fills, "ts", last_ms);
    until(&mut held.events, "ts", last_ms);
    until(&mut held.gaps, "from_ts", last_ms);
    held.end = None;
}

pub fn kept_of(history: &SharedHistory, missed: u64) -> Kept {
    let copied = held(history).clone();
    Kept {
        history: json!({
            "missed": missed,
            "fills": copied.fills,
            "events": copied.events,
            "gaps": copied.gaps,
        }),
        end: copied.end,
        sent: copied.sent,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/history.rs"]
mod tests;
