use super::{Cause, EXIT_PRICE, GROSS_PNL, Scope};
use crate::instrument::InstrumentKey;
use crate::results::events::Event;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use serde_json::Value;
use std::collections::BTreeSet;
use time::Date;

const UNFILLED_AT_CLOSE: &str = "unfilled_at_close";

fn code_of(event: &Event) -> Option<String> {
    let detail: Value = serde_json::from_str(&event.detail).ok()?;
    if let Some(code) = detail.get("unknown").and_then(Value::as_str) {
        return Some(code.to_string());
    }
    let unvalued = detail.get("valued") == Some(&Value::Bool(false));
    (event.kind == UNFILLED_AT_CLOSE && unvalued).then(|| UNFILLED_AT_CLOSE.to_string())
}

fn codes<'a>(events: impl Iterator<Item = &'a Event>) -> Vec<String> {
    let found: BTreeSet<String> = events.filter_map(code_of).collect();
    found.into_iter().collect()
}

pub(super) fn exit_cause(scope: &Scope<'_>, events: &[Event]) -> Option<Cause> {
    let open: Vec<&Trade> = scope
        .trades
        .iter()
        .map(|viewed| &viewed.trade)
        .filter(|trade| trade.exit_price.is_none())
        .collect();
    let held: BTreeSet<InstrumentKey> = open.iter().map(|trade| trade.key).collect();
    let dates = open.iter().map(|trade| trade.entry_date);
    let mut cause = Cause::over(EXIT_PRICE, dates, None, open.len())?;
    let on_held = |event: &&Event| event.key.is_some_and(|key| held.contains(&key));
    cause.engine = codes(events.iter().filter(on_held));
    Some(cause)
}

fn unknown_days(days: &[ViewDay]) -> (Vec<Date>, BTreeSet<Date>) {
    let mut sorted: Vec<&ViewDay> = days.iter().collect();
    sorted.sort_by_key(|viewed| viewed.day.date);
    let mut unknown = Vec::new();
    let mut reached = BTreeSet::new();
    let mut gaps = Vec::new();
    for viewed in sorted {
        let date = viewed.day.date;
        if viewed.day.status.is_gap() {
            gaps.push(date);
            continue;
        }
        if viewed.kept && viewed.day.gross_pnl.is_none() {
            unknown.push(date);
            reached.insert(date);
            reached.extend(gaps.iter().copied());
        }
        gaps.clear();
    }
    (unknown, reached)
}

pub(super) fn gross_cause(days: &[ViewDay], scope: &Scope<'_>, events: &[Event]) -> Option<Cause> {
    let (unknown, reached) = unknown_days(days);
    let trades = scope
        .trades
        .iter()
        .filter(|viewed| viewed.trade.gross_pnl.is_none())
        .count();
    let mut cause = Cause::over(GROSS_PNL, unknown, None, trades)?;
    cause.engine = codes(events.iter().filter(|event| reached.contains(&event.date)));
    Some(cause)
}
