use crate::replay::grid::MILLIS;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default, Clone)]
pub struct History {
    fills: Vec<Value>,
    events: Vec<Value>,
    gaps: Vec<Value>,
}

pub type SharedHistory = Arc<Mutex<History>>;

fn held(history: &SharedHistory) -> MutexGuard<'_, History> {
    history.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn noted(history: &SharedHistory, event: &str, data: &Value) {
    let mut held = held(history);
    let rows = match event {
        "fill" => &mut held.fills,
        "event" => &mut held.events,
        "gap" => &mut held.gaps,
        _ => return,
    };
    rows.push(data.clone());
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
}

pub fn history_of(history: &SharedHistory, missed: u64) -> Value {
    let copied = held(history).clone();
    json!({
        "missed": missed,
        "fills": copied.fills,
        "events": copied.events,
        "gaps": copied.gaps,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/history.rs"]
mod tests;
