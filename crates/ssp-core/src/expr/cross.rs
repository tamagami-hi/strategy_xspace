use super::ast::Direction;
use super::op::Frame;
use super::value::Value;
use crate::clock::ist_date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossFired {
    pub second: u64,
    pub gap_seconds: u64,
    pub across_unknown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Known {
    left: f64,
    right: f64,
    second: u64,
}

#[derive(Debug, Clone)]
pub(super) struct Cross {
    pub(super) direction: Direction,
    pub(super) left: usize,
    pub(super) right: usize,
    pub(super) previous: Option<Known>,
    pub(super) unknown_since: bool,
    pub(super) fired: Option<CrossFired>,
    pub(super) across_sessions: bool,
}

impl Cross {
    pub(super) fn new(direction: Direction, left: usize, right: usize) -> Self {
        Self {
            direction,
            left,
            right,
            previous: None,
            unknown_since: false,
            fired: None,
            across_sessions: false,
        }
    }

    pub(super) fn across_sessions(self) -> Self {
        Self {
            across_sessions: true,
            ..self
        }
    }

    fn swapped(&self, before: Known, now: Known) -> bool {
        match self.direction {
            Direction::Above => before.left <= before.right && now.left > now.right,
            Direction::Below => before.left >= before.right && now.left < now.right,
        }
    }

    fn known(frame: &Frame, left: usize, right: usize) -> Option<Known> {
        Some(Known {
            left: frame.values[left].number()?,
            right: frame.values[right].number()?,
            second: frame.second,
        })
    }

    pub(super) fn run(&mut self, frame: &Frame) -> Value {
        self.fired = None;
        let now = Self::known(frame, self.left, self.right);
        if !frame.fresh[self.left] && !frame.fresh[self.right] {
            if self.previous.is_none() {
                self.previous = now;
            }
            return match (self.previous, now) {
                (Some(_), Some(_)) => Value::Bool(false),
                _ => Value::Unknown,
            };
        }
        let Some(now) = now else {
            self.unknown_since |= self.previous.is_some();
            return Value::Unknown;
        };
        let across = self.unknown_since;
        let reaches = self.previous.filter(|before| {
            self.across_sessions || !across || ist_date(before.second) == ist_date(now.second)
        });
        self.previous = Some(now);
        self.unknown_since = false;
        let Some(before) = reaches else {
            return Value::Unknown;
        };
        let crossed = self.swapped(before, now);
        if crossed {
            self.fired = Some(CrossFired {
                second: now.second,
                gap_seconds: now.second.saturating_sub(before.second),
                across_unknown: across,
            });
        }
        Value::Bool(crossed)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/expr/cross.rs"]
mod tests;
