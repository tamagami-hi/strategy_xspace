use crate::clock::unix_second;
use crate::results::events::Event;
use crate::spec::expressions::Expressions;
use serde_json::json;
use time::{Date, Time};

pub const WARM_UP_RESTARTED: &str = "warm_up_restarted";

#[derive(Debug, Clone)]
pub(super) struct SourceSwitch {
    pub(super) candles: Option<Expressions>,
    pub(super) remembers: bool,
    pub(super) last: Option<bool>,
}

fn name(on_candles: bool) -> &'static str {
    match on_candles {
        true => "candles",
        false => "seconds",
    }
}

fn spelled(on_candles: bool) -> &'static str {
    match on_candles {
        true => "FYERS's candles",
        false => "the archive's seconds",
    }
}

pub(super) fn restarted(date: Date, from: bool, to: bool) -> Event {
    let why = format!(
        "the run moves from {} to {} on {date}, so every expression that remembers earlier samples carries nothing across and starts again here, its warm-up as at a run's start (Q200)",
        spelled(from),
        spelled(to)
    );
    Event {
        ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
        date,
        kind: WARM_UP_RESTARTED.to_string(),
        leg: None,
        security_id: None,
        detail: json!({ "from": name(from), "to": name(to), "why": why }).to_string(),
    }
}
