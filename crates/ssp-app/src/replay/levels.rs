use crate::replay::grid::MILLIS;
use serde_json::{Map, Value, json};
use ssp_core::backtest::level_book::{
    LevelChart, LevelClock, LevelDef, LevelMark, LevelRole, LevelStep, LevelUnit, LevelsSince,
};
use ssp_core::expr::{Anchor, FutureSlot, OptionRef, Side, Strike};
use std::sync::{Arc, Mutex, PoisonError};

const PPB_PER_TEN_THOUSANDTH: f64 = 100_000.0;
const PLACES: f64 = 10_000.0;

pub type SharedLevels = Arc<Mutex<Option<LevelRecord>>>;

#[derive(Debug, Clone, PartialEq)]
pub struct LevelRecord {
    defs: Vec<LevelDef>,
    seconds: Vec<u64>,
    lines: Vec<(usize, Vec<Option<f64>>)>,
    steps: Vec<LevelStep>,
    marks: Vec<(u64, LevelMark)>,
    version: u64,
}

fn role_name(role: LevelRole) -> &'static str {
    match role {
        LevelRole::Stop => "stop",
        LevelRole::Target => "target",
        LevelRole::Judged => "judged",
        LevelRole::Reentry => "reentry",
        LevelRole::Noted => "noted",
        LevelRole::Momentum => "momentum",
        LevelRole::RangeStop => "range_stop",
        LevelRole::Mtm => "mtm",
        LevelRole::Base => "base",
        LevelRole::MaxLoss => "max_loss",
        LevelRole::MaxProfit => "max_profit",
        LevelRole::Hybrid => "hybrid",
        LevelRole::RangeHigh => "range_high",
        LevelRole::RangeLow => "range_low",
        LevelRole::HighTrigger => "high_trigger",
        LevelRole::LowTrigger => "low_trigger",
        LevelRole::TrailingLine => "trailing_line",
        LevelRole::EntryLine => "entry_line",
        LevelRole::Level => "level",
        LevelRole::Line => "line",
        LevelRole::Holds => "holds",
        LevelRole::Live => "live",
        LevelRole::Combined => "combined",
        LevelRole::Rung => "rung",
        LevelRole::Chosen => "chosen",
        LevelRole::BookSide => "book_side",
    }
}

fn unit_name(unit: LevelUnit) -> &'static str {
    match unit {
        LevelUnit::Paise => "paise",
        LevelUnit::Number => "number",
        LevelUnit::Fraction => "fraction",
        LevelUnit::Bool => "bool",
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Call => "CE",
        Side::Put => "PE",
    }
}

fn option_of(kind: &str, option: &OptionRef) -> Value {
    let strike = match option.strike {
        Strike::Exact(paise) => Some(paise),
        Strike::Atm(_) => None,
    };
    json!({"type": kind, "side": side_name(option.side), "strike_paise": strike})
}

fn chart_of(chart: &LevelChart) -> Value {
    match chart {
        LevelChart::Leg(leg) => json!({"type": "leg", "leg": leg}),
        LevelChart::StrategyMtm => json!({"type": "strategy_mtm"}),
        LevelChart::Condition(key) => json!({"type": "condition", "key": key}),
        LevelChart::Anchor(anchor) => match anchor {
            Anchor::Spot => json!({"type": "spot"}),
            Anchor::Vix => json!({"type": "vix"}),
            Anchor::AtmStraddle => json!({"type": "atm_straddle"}),
            Anchor::Straddle(paise) => json!({"type": "straddle", "strike_paise": paise}),
            Anchor::Option(option) => option_of("option", option),
            Anchor::OptionIv(option) => option_of("option_iv", option),
            Anchor::AtmIv => json!({"type": "atm_iv"}),
            Anchor::Future(slot) => json!({"type": "future", "slot": match slot {
                FutureSlot::Current => "current",
                FutureSlot::Mid => "mid",
                FutureSlot::Far => "far",
            }}),
            Anchor::Leg(id) => json!({"type": "condition", "key": id}),
            Anchor::Mtm => json!({"type": "strategy_mtm"}),
        },
    }
}

fn def_of(def: &LevelDef) -> Value {
    json!({
        "key": def.key,
        "role": role_name(def.role),
        "unit": unit_name(def.unit),
        "chart": chart_of(&def.chart),
        "label": def.label,
        "condition": def.condition,
        "part": def.part,
        "clock": match def.clock {
            LevelClock::Step => "step",
            LevelClock::Second => "second",
            LevelClock::Bars => "bars",
            LevelClock::Constant => "constant",
            LevelClock::Changes => "changes",
        },
    })
}

fn rounded(value: f64) -> f64 {
    (value * PLACES).round() / PLACES
}

fn step_value(def: &LevelDef, value: Option<i128>) -> Value {
    match (def.unit, value) {
        (_, None) => Value::Null,
        (LevelUnit::Bool, Some(raw)) => json!(raw),
        (_, Some(ppb)) => json!((ppb as f64 / PPB_PER_TEN_THOUSANDTH).round() / PLACES),
    }
}

fn mark_of(second: u64, mark: &LevelMark) -> Value {
    let ts = second * MILLIS;
    match mark {
        LevelMark::Entry { side, legs } => {
            json!({"ts": ts, "kind": "entry", "side": side, "legs": legs})
        }
        LevelMark::Spent { side, why } => {
            json!({"ts": ts, "kind": "spent", "side": side, "spent": why})
        }
        LevelMark::Exit { index } => json!({"ts": ts, "kind": "exit", "index": index}),
        LevelMark::Breakout { high } => {
            let side = if *high { "high" } else { "low" };
            json!({"ts": ts, "kind": "breakout", "side": side})
        }
    }
}

struct Part<'p> {
    seconds: &'p [u64],
    lines: &'p [(usize, Vec<Option<f64>>)],
    steps: &'p [LevelStep],
    marks: &'p [(u64, LevelMark)],
}

fn data_of(defs: &[LevelDef], part: &Part<'_>, from_start: bool) -> Map<String, Value> {
    let after: Vec<u64> = part
        .seconds
        .windows(2)
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .collect();
    let sparse = |key: &usize| defs[*key].clock == LevelClock::Changes;
    let lines: Map<String, Value> = part
        .lines
        .iter()
        .filter(|(key, _)| !sparse(key))
        .map(|(key, values)| {
            let values = values.iter().map(|value| json!(value.map(rounded)));
            (defs[*key].key.clone(), Value::Array(values.collect()))
        })
        .collect();
    let changes: Map<String, Value> = part
        .lines
        .iter()
        .filter(|(key, _)| sparse(key))
        .map(|(key, values)| {
            let whole = defs[*key].unit == LevelUnit::Paise;
            let known = values.iter().enumerate();
            let pairs = known.filter_map(|(at, value)| {
                let value = (*value)?;
                Some(if whole {
                    json!([at, value.round() as i64])
                } else {
                    json!([at, rounded(value)])
                })
            });
            (defs[*key].key.clone(), Value::Array(pairs.collect()))
        })
        .collect();
    let steps = part.steps.iter().map(|step| {
        let def = &defs[step.key];
        let value = step_value(def, step.value);
        json!({"ts": step.second * MILLIS, "key": def.key, "value": value})
    });
    let marks = part
        .marks
        .iter()
        .map(|(second, mark)| mark_of(*second, mark));
    let mut data = Map::new();
    data.insert("from_start".into(), json!(from_start));
    data.insert(
        "from_ts".into(),
        json!(part.seconds.first().map(|first| first * MILLIS)),
    );
    data.insert("after".into(), json!(after));
    data.insert("lines".into(), Value::Object(lines));
    data.insert("changes".into(), Value::Object(changes));
    data.insert("steps".into(), Value::Array(steps.collect()));
    data.insert("marks".into(), Value::Array(marks.collect()));
    data
}

impl LevelRecord {
    pub fn of(since: LevelsSince, version: u64) -> Option<Self> {
        Some(Self {
            defs: since.defs?,
            seconds: since.seconds,
            lines: since.lines,
            steps: since.steps,
            marks: since.marks,
            version,
        })
    }

    pub fn last_second(&self) -> Option<u64> {
        self.seconds.last().copied()
    }

    fn append(&mut self, since: &LevelsSince) {
        self.seconds.extend(&since.seconds);
        for ((_, held), (_, more)) in self.lines.iter_mut().zip(&since.lines) {
            held.extend(more);
        }
        self.steps.extend(&since.steps);
        self.marks.extend(since.marks.iter().cloned());
    }

    pub fn whole(&self, rewound_to: Option<u64>) -> Value {
        let part = Part {
            seconds: &self.seconds,
            lines: &self.lines,
            steps: &self.steps,
            marks: &self.marks,
        };
        let mut data = data_of(&self.defs, &part, true);
        let defs = self.defs.iter().map(def_of).collect();
        data.insert("defs".into(), Value::Array(defs));
        if let Some(second) = rewound_to {
            data.insert("rewound_to_ts".into(), json!(second * MILLIS));
        }
        Value::Object(data)
    }

    fn since(&self, since: &LevelsSince) -> Value {
        let part = Part {
            seconds: &since.seconds,
            lines: &since.lines,
            steps: &since.steps,
            marks: &since.marks,
        };
        Value::Object(data_of(&self.defs, &part, false))
    }
}

fn has_news(since: &LevelsSince) -> bool {
    !since.seconds.is_empty() || !since.steps.is_empty() || !since.marks.is_empty()
}

pub fn held(levels: &SharedLevels) -> std::sync::MutexGuard<'_, Option<LevelRecord>> {
    levels.lock().unwrap_or_else(PoisonError::into_inner)
}

pub type Copied<T> = (T, Option<Value>, u64);

pub fn listened<T>(levels: &SharedLevels, subscribe: impl FnOnce() -> T) -> Copied<T> {
    let (heard, copied) = {
        let record = held(levels);
        (subscribe(), record.clone())
    };
    let version = copied.as_ref().map_or(0, |record| record.version);
    (heard, copied.map(|record| record.whole(None)), version)
}

pub fn kept(
    levels: &SharedLevels,
    since: LevelsSince,
    rewound_to: Option<u64>,
    send: impl FnOnce(Value, u64),
) {
    let mut record = held(levels);
    let version = record.as_ref().map_or(0, |held| held.version) + 1;
    let restarted = since.defs.is_some();
    let data = match record.as_mut() {
        Some(held) if !restarted => has_news(&since).then(|| {
            held.append(&since);
            held.version = version;
            held.since(&since)
        }),
        _ => LevelRecord::of(since, version).map(|fresh| {
            let data = fresh.whole(rewound_to);
            *record = Some(fresh);
            data
        }),
    };
    if let Some(data) = data {
        send(data, version);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/levels.rs"]
mod tests;
