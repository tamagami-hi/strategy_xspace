use crate::replay::grid::MILLIS;
use crate::replay::refusal::Refusal;
use serde_json::{Value, json};
use ssp_core::archive::chain::day::DayColumns;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    Target { paise: i64 },
    StopLoss { paise: i64 },
    Delta { level: f64, crosses: Watching },
    Underlying { paise: i64, crosses: Watching },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watching {
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    Paise(i64),
    Delta(f64),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Readings {
    pub mtm_paise: Option<i64>,
    pub spot_paise: Option<i64>,
    pub delta: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alert {
    pub id: u16,
    pub rule: Rule,
    pub set_second: u64,
    pub watching: Option<Watching>,
    pub fired: Option<(u64, Reading)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alerts {
    list: Vec<Alert>,
    next: Option<u16>,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            next: Some(1),
        }
    }
}

impl Reading {
    fn paise(self) -> Option<i64> {
        match self {
            Self::Paise(paise) => Some(paise),
            Self::Delta(_) => None,
        }
    }

    fn number(self) -> f64 {
        match self {
            Self::Paise(paise) => paise as f64,
            Self::Delta(delta) => delta,
        }
    }
}

impl Rule {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Target { .. } => "target",
            Self::StopLoss { .. } => "stop_loss",
            Self::Delta { .. } => "delta",
            Self::Underlying { .. } => "underlying",
        }
    }

    pub fn needs_delta(self) -> bool {
        matches!(self, Self::Delta { .. })
    }

    fn threshold(self) -> Reading {
        match self {
            Self::Target { paise } | Self::Underlying { paise, .. } => Reading::Paise(paise),
            Self::StopLoss { paise } => Reading::Paise(-paise),
            Self::Delta { level, .. } => Reading::Delta(level),
        }
    }

    fn reading(self, readings: &Readings) -> Option<Reading> {
        match self {
            Self::Target { .. } | Self::StopLoss { .. } => readings.mtm_paise.map(Reading::Paise),
            Self::Underlying { .. } => readings.spot_paise.map(Reading::Paise),
            Self::Delta { .. } => readings.delta.map(Reading::Delta),
        }
    }

    pub fn crosses(self) -> Option<Watching> {
        match self {
            Self::Target { .. } | Self::StopLoss { .. } => None,
            Self::Delta { crosses, .. } | Self::Underlying { crosses, .. } => Some(crosses),
        }
    }

    fn watching(self, readings: &Readings) -> Option<Watching> {
        let crosses = match self {
            Self::Target { .. } => return Some(Watching::Rising),
            Self::StopLoss { .. } => return Some(Watching::Falling),
            Self::Delta { crosses, .. } | Self::Underlying { crosses, .. } => crosses,
        };
        let (value, level) = (self.reading(readings)?.number(), self.threshold().number());
        let before = match crosses {
            Watching::Rising => value < level,
            Watching::Falling => value > level,
        };
        before.then_some(crosses)
    }
}

fn reached(watching: Watching, value: Reading, level: Reading) -> bool {
    match watching {
        Watching::Rising => value.number() >= level.number(),
        Watching::Falling => value.number() <= level.number(),
    }
}

impl Alert {
    fn check(&mut self, second: u64, readings: &Readings) {
        let Some(value) = self.rule.reading(readings).filter(|_| self.fired.is_none()) else {
            return;
        };
        match self.watching {
            None => self.watching = self.rule.watching(readings),
            Some(watching) if reached(watching, value, self.rule.threshold()) => {
                self.fired = Some((second, value));
            }
            Some(_) => {}
        }
    }

    fn unfired(&self) -> Result<(), Refusal> {
        match self.fired {
            Some((second, _)) => Err(Refusal::AlertFired {
                alert: self.id,
                second,
            }),
            None => Ok(()),
        }
    }
}

impl Alerts {
    pub fn list(&self) -> &[Alert] {
        &self.list
    }

    pub fn armed(&self) -> bool {
        self.list.iter().any(|alert| alert.fired.is_none())
    }

    pub fn wants_delta(&self) -> bool {
        let armed = self.list.iter().filter(|alert| alert.fired.is_none());
        armed.into_iter().any(|alert| alert.rule.needs_delta())
    }

    fn found(&mut self, id: u16) -> Result<&mut Alert, Refusal> {
        let found = self.list.iter_mut().find(|alert| alert.id == id);
        found.ok_or(Refusal::NoAlert { alert: id })
    }

    pub fn add(&mut self, rule: Rule, second: u64, readings: &Readings) -> Result<Alert, Refusal> {
        let id = self.next.ok_or(Refusal::AlertsFull)?;
        self.next = id.checked_add(1);
        let alert = Alert {
            id,
            rule,
            set_second: second,
            watching: rule.watching(readings),
            fired: None,
        };
        self.list.push(alert);
        Ok(alert)
    }

    pub fn edit(
        &mut self,
        id: u16,
        rule: Rule,
        second: u64,
        readings: &Readings,
    ) -> Result<Alert, Refusal> {
        let alert = self.found(id)?;
        alert.unfired()?;
        alert.rule = rule;
        alert.set_second = second;
        alert.watching = rule.watching(readings);
        Ok(*alert)
    }

    pub fn remove(&mut self, id: u16) -> Result<(), Refusal> {
        self.found(id)?.unfired()?;
        self.list.retain(|alert| alert.id != id);
        Ok(())
    }

    pub fn check(&mut self, second: u64, readings: &Readings) {
        for alert in &mut self.list {
            alert.check(second, readings);
        }
    }

    pub fn rewound(&mut self, readings: &Readings) {
        for alert in self.list.iter_mut().filter(|alert| alert.fired.is_none()) {
            alert.watching = alert.rule.watching(readings);
        }
    }
}

fn crosses_name(crosses: Watching) -> &'static str {
    match crosses {
        Watching::Rising => "above",
        Watching::Falling => "below",
    }
}

fn watching_name(watching: Option<Watching>) -> Option<&'static str> {
    watching.map(|watching| match watching {
        Watching::Rising => "rising",
        Watching::Falling => "falling",
    })
}

pub fn alert_view(alert: &Alert) -> Value {
    let fired_ts = alert.fired.map(|(second, _)| second * MILLIS);
    let mut view = json!({
        "id": alert.id,
        "kind": alert.rule.kind(),
        "set_ts": alert.set_second * MILLIS,
        "watching": watching_name(alert.watching),
        "fired_ts": fired_ts,
    });
    let fired = alert.fired.map(|(_, value)| value);
    match alert.rule {
        Rule::Target { paise } | Rule::StopLoss { paise } | Rule::Underlying { paise, .. } => {
            view["level_paise"] = json!(paise);
            view["fired_paise"] = json!(fired.and_then(Reading::paise));
        }
        Rule::Delta { level, .. } => {
            view["level"] = json!(level);
            view["fired_delta"] = json!(fired.map(Reading::number));
        }
    }
    if let Some(crosses) = alert.rule.crosses() {
        view["crosses"] = json!(crosses_name(crosses));
    }
    view
}

pub fn alerts_view(alerts: &Alerts) -> Value {
    Value::Array(alerts.list().iter().map(alert_view).collect())
}

pub type Quotes = Option<Arc<DayColumns>>;

pub enum AlertAsked {
    List,
    Add(Rule),
    Edit(u16, Rule),
    Remove(u16),
}

impl AlertAsked {
    pub fn changes(&self) -> bool {
        !matches!(self, Self::List)
    }
}
