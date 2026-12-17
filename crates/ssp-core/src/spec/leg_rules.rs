use super::document::{CheckOn, LegRisk, Reentry};
use super::issue::{Code, Issue, Pointer};
use super::json::parse;
use super::params::check_params;
use super::read::Reader;
use super::read_legs::reentry;
use super::read_risk::risk;
use super::validate_risk::risk_rules;
use std::collections::BTreeMap;

pub const LEG_RULE_KEYS: [&str; 2] = ["risk", "reentry"];
const CANDLE_CLOSE: &str = "the simulator judges a leg on each second's price, or each minute's high, low and close on candles: check_on is ltp";
const NO_TOUCH: &str =
    "the simulator holds only each contract's last price, no bid or ask: check_on is ltp";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegRules {
    pub risk: LegRisk,
    pub reentry: Option<Reentry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuledLeg {
    pub option: bool,
}

fn not_json(offset: usize, expected: &str) -> Issue {
    let message = format!("not JSON: expected {expected} at byte {offset}");
    Issue::new(Code::Type, &Pointer::root(), message)
}

pub fn read_leg_rules(text: &str, leg: RuledLeg) -> Result<LegRules, Vec<Issue>> {
    let json = parse(text).map_err(|error| vec![not_json(error.offset, error.expected)])?;
    let mut reader = Reader::default();
    let root = Pointer::root();
    let read = reader
        .object(&json, &root, &LEG_RULE_KEYS, &[])
        .and_then(|fields| {
            let risk = reader.field(&fields, "risk", risk);
            let reentry = reader.optional(&fields, "reentry", reentry);
            Some(LegRules {
                risk: risk?,
                reentry: reentry?,
            })
        });
    check_params(&mut reader, &BTreeMap::new());
    let mut issues = reader.issues;
    if let Some(rules) = &read {
        let mut error = |code: Code, path: Pointer, message: &str| {
            issues.push(Issue::new(code, &path, message));
        };
        let at = root.key("risk");
        risk_rules(&rules.risk, leg.option, &at, &mut error);
        match rules.risk.check_on {
            CheckOn::CandleClose { .. } => error(Code::Type, at.key("check_on"), CANDLE_CLOSE),
            CheckOn::Touch => error(Code::Type, at.key("check_on"), NO_TOUCH),
            CheckOn::Ltp => {}
        }
    }
    match (read, issues.is_empty()) {
        (Some(rules), true) => Ok(rules),
        _ => Err(issues),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/leg_rules.rs"]
mod tests;
