use crate::expr::value::Value;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    Lowest,
    Highest,
}

impl Reach {
    fn outlasts(self, newer: f64, older: f64) -> bool {
        match self {
            Self::Lowest => newer <= older,
            Self::Highest => newer >= older,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Extreme {
    reach: Reach,
    span: u64,
    kept: VecDeque<(u64, f64, Value)>,
}

impl Extreme {
    pub(crate) fn new(reach: Reach, span: u32) -> Self {
        Self {
            reach,
            span: u64::from(span),
            kept: VecDeque::new(),
        }
    }

    pub(crate) fn push(&mut self, measured: &Value, kept: &Value, second: u64) -> Value {
        let oldest = second.saturating_sub(self.span);
        while self.kept.front().is_some_and(|(at, _, _)| *at < oldest) {
            self.kept.pop_front();
        }
        let extreme = self
            .kept
            .front()
            .map_or(Value::Unknown, |(_, _, value)| value.clone());
        if let Some(number) = measured.number() {
            let reach = self.reach;
            while self
                .kept
                .back()
                .is_some_and(|(_, older, _)| reach.outlasts(number, *older))
            {
                self.kept.pop_back();
            }
            self.kept.push_back((second, number, kept.clone()));
        }
        extreme
    }
}

#[derive(Debug, Clone)]
pub(crate) struct LastWhen {
    span: u64,
    latest: Option<(u64, Value)>,
}

impl LastWhen {
    pub(crate) fn new(span: u32) -> Self {
        Self {
            span: u64::from(span),
            latest: None,
        }
    }

    fn push(&mut self, condition: &Value, kept: &Value, second: u64) -> Value {
        let oldest = second.saturating_sub(self.span);
        let found = self
            .latest
            .as_ref()
            .filter(|(at, _)| *at >= oldest)
            .map_or(Value::Unknown, |(_, value)| value.clone());
        if condition.is_true() {
            self.latest = Some((second, kept.clone()));
        }
        found
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Memory {
    LastWhen(LastWhen),
    At(Extreme),
}

impl Memory {
    pub(crate) fn push(&mut self, first: &Value, kept: &Value, second: u64) -> Value {
        match self {
            Self::LastWhen(state) => state.push(first, kept, second),
            Self::At(state) => state.push(first, kept, second),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Ago {
    span: u64,
    kept: VecDeque<(u64, Value)>,
}

impl Ago {
    pub(crate) fn new(span: u32) -> Self {
        Self {
            span: u64::from(span),
            kept: VecDeque::new(),
        }
    }

    pub(crate) fn push(&mut self, sample: &Value, second: u64) -> Value {
        self.kept.push_back((second, sample.clone()));
        let Some(then) = second.checked_sub(self.span) else {
            return Value::Unknown;
        };
        while self.kept.get(1).is_some_and(|(at, _)| *at <= then) {
            self.kept.pop_front();
        }
        match self.kept.front() {
            Some((at, value)) if *at <= then => value.clone(),
            _ => Value::Unknown,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Lookback {
    Extreme(Extreme),
    Ago(Ago),
}

impl Lookback {
    pub(crate) fn push(&mut self, sample: &Value, second: u64) -> Value {
        match self {
            Self::Extreme(state) => state.push(sample, sample, second),
            Self::Ago(state) => state.push(sample, second),
        }
    }
}
