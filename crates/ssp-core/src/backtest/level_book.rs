use super::day::DayRun;
use crate::sim::day::Mark;
use crate::spec::document::{CheckOn, Document, ReentryKind};
use crate::spec::in_force::{BookInForce, InForce, LegInForce};
use crate::view::Holds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelRole {
    Stop,
    Target,
    Judged,
    Reentry,
    Noted,
    Momentum,
    Mtm,
    Base,
    MaxLoss,
    MaxProfit,
    Hybrid,
}

impl LevelRole {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Target => "target",
            Self::Judged => "judged",
            Self::Reentry => "reentry",
            Self::Noted => "noted",
            Self::Momentum => "momentum",
            Self::Mtm => "mtm",
            Self::Base => "base",
            Self::MaxLoss => "max_loss",
            Self::MaxProfit => "max_profit",
            Self::Hybrid => "hybrid",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelChart {
    Leg(u16),
    StrategyMtm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelDef {
    pub key: String,
    pub role: LevelRole,
    pub chart: LevelChart,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelStep {
    pub second: u64,
    pub key: usize,
    pub value: Option<i128>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelsSince {
    pub defs: Option<Vec<LevelDef>>,
    pub seconds: Vec<u64>,
    pub lines: Vec<(usize, Vec<Option<f64>>)>,
    pub steps: Vec<LevelStep>,
}

type LegRead = fn(&LegInForce) -> Option<i128>;
type BookRead = fn(&BookInForce) -> Option<i128>;

#[derive(Debug, Clone, Copy)]
enum Read {
    Leg(usize, LegRead),
    Book(BookRead),
    Hybrid(&'static str),
}

impl Read {
    fn of(self, found: &InForce) -> Option<i128> {
        match self {
            Self::Leg(index, field) => found.legs.get(index).and_then(field),
            Self::Book(field) => field(&found.book),
            Self::Hybrid(name) => found
                .book
                .hybrid
                .iter()
                .find(|(stop, _)| *stop == name)
                .map(|(_, level)| *level),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LevelBook {
    defs: Vec<LevelDef>,
    reads: Vec<(usize, Read)>,
    last: Vec<Option<i128>>,
    steps: Vec<LevelStep>,
    mtm: usize,
    seconds: Vec<u64>,
    lines: Vec<Option<f64>>,
    taken: (usize, usize),
    defs_sent: bool,
}

struct Defs {
    defs: Vec<LevelDef>,
    reads: Vec<(usize, Read)>,
}

impl Defs {
    fn add(&mut self, key: String, role: LevelRole, chart: LevelChart, label: String) -> usize {
        self.defs.push(LevelDef {
            key,
            role,
            chart,
            label,
        });
        self.defs.len() - 1
    }

    fn step(&mut self, key: String, role: LevelRole, chart: LevelChart, label: &str, read: Read) {
        let index = self.add(key, role, chart, label.to_string());
        self.reads.push((index, read));
    }
}

fn at_cost(kind: ReentryKind) -> bool {
    matches!(kind, ReentryKind::ReCost | ReentryKind::ReCostReverse)
}

fn leg_defs(defs: &mut Defs, document: &Document) {
    let overall_at_cost = document
        .overall_reentry
        .as_ref()
        .is_some_and(|reentry| at_cost(reentry.kind));
    for (index, leg) in document.every_leg().enumerate() {
        let chart = || LevelChart::Leg(index as u16);
        let key = |name: &str| format!("leg:{index}:{name}");
        let label = |what: &str| format!("{} {what}", leg.id);
        let mut reads: Vec<(&str, LevelRole, LegRead)> = vec![
            ("stop", LevelRole::Stop, |leg| leg.stop),
            ("target", LevelRole::Target, |leg| leg.target),
        ];
        if !matches!(leg.risk.check_on, CheckOn::Ltp) {
            reads.push(("judged", LevelRole::Judged, |leg| leg.judged));
        }
        let leg_at_cost = leg
            .reentry
            .as_ref()
            .is_some_and(|reentry| at_cost(reentry.kind));
        if leg_at_cost || overall_at_cost {
            reads.push(("reentry", LevelRole::Reentry, |leg| leg.reentry));
        }
        if leg.momentum.is_some() {
            reads.push(("noted", LevelRole::Noted, |leg| leg.noted));
            reads.push(("momentum", LevelRole::Momentum, |leg| leg.momentum));
        }
        for (name, role, field) in reads {
            let read = Read::Leg(index, field);
            defs.step(key(name), role, chart(), &label(name), read);
        }
    }
}

fn book_defs(defs: &mut Defs, document: &Document) {
    let Some(risk) = &document.overall_risk else {
        return;
    };
    let chart = || LevelChart::StrategyMtm;
    let mut reads: Vec<(&str, LevelRole, BookRead)> =
        vec![("base", LevelRole::Base, |book| book.base)];
    if risk.stop_loss.is_some() || risk.lock_and_trail.is_some() {
        reads.push(("stop", LevelRole::Stop, |book| book.stop));
    }
    if risk.target.is_some() {
        reads.push(("target", LevelRole::Target, |book| book.target));
    }
    if let Some(limits) = &risk.daily_limits {
        if limits.max_loss_paise.is_some() {
            reads.push(("max_loss", LevelRole::MaxLoss, |book| book.max_loss));
        }
        if limits.max_profit_paise.is_some() {
            reads.push(("max_profit", LevelRole::MaxProfit, |book| book.max_profit));
        }
    }
    for (name, role, field) in reads {
        let label = format!("overall {}", name.replace('_', " "));
        defs.step(
            format!("book:{name}"),
            role,
            chart(),
            &label,
            Read::Book(field),
        );
    }
    let Some(hybrid) = &risk.hybrid_stop_loss else {
        return;
    };
    let mut stops = vec!["base", "hard"];
    if hybrid.trail_down_with_profit && hybrid.trail_distance_paise.is_some() {
        stops.push("trail");
    }
    for stop in stops {
        let label = format!("hybrid stop {stop}");
        let key = format!("book:hybrid:{stop}");
        defs.step(key, LevelRole::Hybrid, chart(), &label, Read::Hybrid(stop));
    }
}

impl LevelBook {
    pub fn open(document: &Document) -> Self {
        let mut defs = Defs {
            defs: Vec::new(),
            reads: Vec::new(),
        };
        let mtm = defs.add(
            "book:mtm".into(),
            LevelRole::Mtm,
            LevelChart::StrategyMtm,
            "strategy MTM, gross".into(),
        );
        leg_defs(&mut defs, document);
        book_defs(&mut defs, document);
        Self {
            last: vec![None; defs.defs.len()],
            defs: defs.defs,
            reads: defs.reads,
            steps: Vec::new(),
            mtm,
            seconds: Vec::new(),
            lines: Vec::new(),
            taken: (0, 0),
            defs_sent: false,
        }
    }

    pub fn defs(&self) -> &[LevelDef] {
        &self.defs
    }

    pub fn record(&mut self, second: u64, found: &InForce) {
        for (key, read) in &self.reads {
            let value = read.of(found);
            if value != self.last[*key] {
                self.last[*key] = value;
                self.steps.push(LevelStep {
                    second,
                    key: *key,
                    value,
                });
            }
        }
        self.seconds.push(second);
        self.lines.push(found.book.mtm.map(|paise| paise as f64));
    }

    pub fn take(&mut self) -> LevelsSince {
        let (seconds, steps) = self.taken;
        self.taken = (self.seconds.len(), self.steps.len());
        let defs = (!self.defs_sent).then(|| self.defs.clone());
        self.defs_sent = true;
        LevelsSince {
            defs,
            seconds: self.seconds[seconds..].to_vec(),
            lines: vec![(self.mtm, self.lines[seconds..].to_vec())],
            steps: self.steps[steps..].to_vec(),
        }
    }
}

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn record_levels(&mut self) {
        self.levels = Some(LevelBook::open(self.strategy.rules_document()));
    }

    pub fn take_levels(&mut self) -> Option<LevelsSince> {
        self.levels.as_mut().map(LevelBook::take)
    }

    pub(super) fn keep_levels(&mut self, second: u64, mark: &Mark) {
        let Some(book) = self.levels.as_mut() else {
            return;
        };
        let ltp_mtm = mark
            .realised
            .zip(mark.unrealised)
            .and_then(|(realised, unrealised)| realised.checked_add(unrealised));
        if let Some(found) = self.strategy.in_force(&self.sim, second, ltp_mtm) {
            book.record(second, &found);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/level_book.rs"]
mod tests;
