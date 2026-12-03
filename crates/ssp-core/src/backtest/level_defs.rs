use super::level_parts::{momentum_defs, part_defs};
use super::level_reads::{BookRead, Condition, LegRead, LineRead, RangeRead, StepRead};
use crate::expr::Anchor;
use crate::spec::document::FutureSlot as LegSlot;
use crate::spec::document::{Books, BreakoutSource, CheckOn, Document, Entry, ReentryKind};
use crate::spec::in_force_lines::Comparisons;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelRole {
    Stop,
    Target,
    Judged,
    Reentry,
    Noted,
    Momentum,
    RangeStop,
    Mtm,
    Base,
    MaxLoss,
    MaxProfit,
    Hybrid,
    RangeHigh,
    RangeLow,
    HighTrigger,
    LowTrigger,
    TrailingLine,
    EntryLine,
    Level,
    Line,
    Holds,
    Live,
    Combined,
    Rung,
    Chosen,
    BookSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelChart {
    Leg(u16),
    StrategyMtm,
    Anchor(Anchor),
    Condition(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelUnit {
    Paise,
    Number,
    Fraction,
    Bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelClock {
    Step,
    Second,
    Bars,
    Constant,
    Changes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelDef {
    pub key: String,
    pub role: LevelRole,
    pub chart: LevelChart,
    pub label: String,
    pub unit: LevelUnit,
    pub clock: LevelClock,
    pub condition: Option<String>,
    pub part: Option<usize>,
}

pub(super) struct Defs {
    pub(super) defs: Vec<LevelDef>,
    pub(super) steps: Vec<(usize, StepRead)>,
    pub(super) lines: Vec<(usize, LineRead, LevelClock)>,
}

pub(super) struct Named<'n> {
    key: String,
    role: LevelRole,
    chart: LevelChart,
    label: &'n str,
}

impl Defs {
    fn add(&mut self, named: Named<'_>, unit: LevelUnit, clock: LevelClock) -> usize {
        self.defs.push(LevelDef {
            key: named.key,
            role: named.role,
            chart: named.chart,
            label: named.label.to_string(),
            unit,
            clock,
            condition: None,
            part: None,
        });
        self.defs.len() - 1
    }

    pub(super) fn step(&mut self, named: Named<'_>, unit: LevelUnit, read: StepRead) {
        let index = self.add(named, unit, LevelClock::Step);
        self.steps.push((index, read));
    }

    pub(super) fn line(
        &mut self,
        named: Named<'_>,
        unit: LevelUnit,
        clock: LevelClock,
        read: LineRead,
    ) {
        let index = self.add(named, unit, clock);
        self.lines.push((index, read, clock));
    }

    pub(super) fn of_part(&mut self, condition: &str, part: usize) {
        if let Some(last) = self.defs.last_mut() {
            last.condition = Some(condition.to_string());
            last.part = Some(part);
        }
    }
}

fn at_cost(kind: ReentryKind) -> bool {
    matches!(kind, ReentryKind::ReCost | ReentryKind::ReCostReverse)
}

pub(super) fn named(key: String, role: LevelRole, chart: LevelChart, label: &str) -> Named<'_> {
    Named {
        key,
        role,
        chart,
        label,
    }
}

fn source_chart(document: &Document, source: &BreakoutSource) -> LevelChart {
    match source {
        BreakoutSource::Spot => LevelChart::Anchor(Anchor::Spot),
        BreakoutSource::Future(slot) => LevelChart::Anchor(Anchor::Future(match slot {
            LegSlot::Current => crate::expr::FutureSlot::Current,
            LegSlot::Mid => crate::expr::FutureSlot::Mid,
            LegSlot::Far => crate::expr::FutureSlot::Far,
        })),
        BreakoutSource::Leg(id) => {
            let found = document.every_leg().position(|leg| leg.id == *id);
            found.map_or(LevelChart::Condition("entry:breakout".into()), |index| {
                LevelChart::Leg(index as u16)
            })
        }
    }
}

fn leg_defs(defs: &mut Defs, document: &Document) {
    let overall_at_cost = document
        .overall_reentry
        .as_ref()
        .is_some_and(|reentry| at_cost(reentry.kind));
    let range = match &document.entry {
        Entry::RangeBreakout(rule) if rule.stop_loss_at_range.is_some() => {
            Some(source_chart(document, &rule.source))
        }
        _ => None,
    };
    for (index, leg) in document.every_leg().enumerate() {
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
            let label = format!("{} {name}", leg.id);
            let chart = LevelChart::Leg(index as u16);
            let key = format!("leg:{index}:{name}");
            let read = StepRead::Leg(index, field);
            defs.step(named(key, role, chart, &label), LevelUnit::Paise, read);
        }
        if let Some(chart) = &range {
            let label = format!("{} range stop", leg.id);
            let key = format!("leg:{index}:range_stop");
            let read = StepRead::Leg(index, |leg| leg.range_stop);
            let role = LevelRole::RangeStop;
            defs.step(
                named(key, role, chart.clone(), &label),
                LevelUnit::Paise,
                read,
            );
        }
    }
}

fn book_defs(defs: &mut Defs, document: &Document) {
    let Some(risk) = &document.overall_risk else {
        return;
    };
    let mut reads: Vec<(&str, LevelRole, BookRead)> =
        vec![("base", LevelRole::Base, |book| book.base)];
    let side_stops = match &document.entry {
        Entry::ConditionSides { sides, .. } => sides.iter().any(|side| side.stop_loss.is_some()),
        _ => false,
    };
    if risk.stop_loss.is_some() || risk.lock_and_trail.is_some() || side_stops {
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
        let key = format!("book:{name}");
        let chart = LevelChart::StrategyMtm;
        defs.step(
            named(key, role, chart, &label),
            LevelUnit::Paise,
            StepRead::Book(field),
        );
    }
    if matches!(
        document.entry,
        Entry::ConditionSides {
            books: Books::PerSide,
            ..
        }
    ) {
        let chart = LevelChart::StrategyMtm;
        let found = named(
            "book:side".into(),
            LevelRole::BookSide,
            chart,
            "the open side",
        );
        defs.step(found, LevelUnit::Number, StepRead::Book(|book| book.side));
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
        let chart = LevelChart::StrategyMtm;
        let found = named(key, LevelRole::Hybrid, chart, &label);
        defs.step(found, LevelUnit::Paise, StepRead::Hybrid(stop));
    }
}

fn range_defs(defs: &mut Defs, document: &Document) {
    let Entry::RangeBreakout(rule) = &document.entry else {
        return;
    };
    let reads: [(&str, LevelRole, RangeRead); 4] = [
        ("high", LevelRole::RangeHigh, |range| range.high),
        ("low", LevelRole::RangeLow, |range| range.low),
        ("high_trigger", LevelRole::HighTrigger, |range| {
            range.high_trigger
        }),
        ("low_trigger", LevelRole::LowTrigger, |range| {
            range.low_trigger
        }),
    ];
    for (name, role, field) in reads {
        let label = format!("range {}", name.replace('_', " "));
        let chart = source_chart(document, &rule.source);
        let found = named(format!("range:{name}"), role, chart, &label);
        defs.step(found, LevelUnit::Paise, StepRead::Range(field));
    }
}

pub(super) fn defs_of(document: &Document, comparisons: &Comparisons) -> Defs {
    let mut defs = Defs {
        defs: Vec::new(),
        steps: Vec::new(),
        lines: Vec::new(),
    };
    let mtm = named(
        "book:mtm".into(),
        LevelRole::Mtm,
        LevelChart::StrategyMtm,
        "strategy MTM, gross",
    );
    defs.line(mtm, LevelUnit::Paise, LevelClock::Second, LineRead::Mtm);
    leg_defs(&mut defs, document);
    book_defs(&mut defs, document);
    range_defs(&mut defs, document);
    momentum_defs(&mut defs, document);
    for (side, parts) in comparisons.entries.iter().enumerate() {
        part_defs(&mut defs, document, Condition::Entry(side), parts);
    }
    for (index, parts) in comparisons.exits.iter().enumerate() {
        let side = comparisons.exit_owners.get(index).copied().flatten();
        part_defs(&mut defs, document, Condition::Exit { index, side }, parts);
    }
    defs
}
