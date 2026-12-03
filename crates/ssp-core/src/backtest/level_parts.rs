use super::level_defs::{Defs, LevelChart, LevelClock, LevelRole, LevelUnit, named};
use super::level_reads::{Condition, LineRead, StepRead, Truth};
use crate::expr::{Anchor, Compared, Operand, OperandClock, ValueType};
use crate::spec::document::{Document, Entry};

fn unit_of(anchor: Option<&Anchor>, ty: ValueType) -> LevelUnit {
    match (anchor, ty) {
        (Some(Anchor::Vix), _) => LevelUnit::Number,
        (Some(Anchor::OptionIv(_) | Anchor::AtmIv), _) => LevelUnit::Fraction,
        (Some(_), _) | (None, ValueType::Price) => LevelUnit::Paise,
        (None, _) => LevelUnit::Number,
    }
}

fn chart_of(document: &Document, anchor: Option<&Anchor>, own: &str) -> LevelChart {
    match anchor {
        Some(Anchor::Mtm) => LevelChart::StrategyMtm,
        Some(Anchor::Leg(id)) => {
            let found = document.every_leg().position(|leg| leg.id == *id);
            found.map_or(LevelChart::Condition(own.into()), |index| {
                LevelChart::Leg(index as u16)
            })
        }
        Some(anchor) => LevelChart::Anchor(anchor.clone()),
        None => LevelChart::Condition(own.into()),
    }
}

fn role_of(operand: &Operand, other: &Operand, exit: bool) -> LevelRole {
    match (operand.clock, other.is_anchor_read, exit) {
        (OperandClock::Constant, ..) => LevelRole::Level,
        (_, true, true) => LevelRole::TrailingLine,
        (_, true, false) => LevelRole::EntryLine,
        _ => LevelRole::Line,
    }
}

fn clock_of(clock: OperandClock) -> LevelClock {
    match clock {
        OperandClock::Constant => LevelClock::Constant,
        OperandClock::Bars(_) => LevelClock::Bars,
        OperandClock::Second | OperandClock::Scalar => LevelClock::Second,
    }
}

pub(super) fn part_defs(
    defs: &mut Defs,
    document: &Document,
    condition: Condition,
    parts: &[Compared],
) {
    let (name, exit) = match condition {
        Condition::Entry(side) => (format!("entry:{side}"), false),
        Condition::Exit { index, side: None } => (format!("exit:{index}"), true),
        Condition::Exit {
            index,
            side: Some(side),
        } => (format!("side_exit:{side}:{index}"), true),
    };
    for (index, part) in parts.iter().enumerate() {
        let own = format!("{name}:{index}");
        let anchor = part.anchor();
        let chart = chart_of(document, anchor, &own);
        let operands = [
            (&part.left, &part.right, true),
            (&part.right, &part.left, false),
        ];
        for (operand, other, left) in operands.into_iter().filter(|_| part.is_drawn()) {
            if anchor.is_some() && operand.is_anchor_read {
                continue;
            }
            let side = if left { "left" } else { "right" };
            let role = role_of(operand, other, exit);
            let found = named(format!("{own}:{side}"), role, chart.clone(), &operand.text);
            let unit = unit_of(anchor, operand.ty);
            let read = LineRead::Operand(condition, index, left);
            defs.line(found, unit, clock_of(operand.clock), read);
            defs.of_part(&name, index);
            for (at, rung) in operand.rungs.iter().enumerate() {
                let key = format!("{own}:{side}:rung:{at}");
                let found = named(key, LevelRole::Rung, chart.clone(), &rung.label);
                let read = LineRead::Rung(condition, index, left, at, operand.rung_scale);
                defs.line(found, unit, LevelClock::Changes, read);
                defs.of_part(&name, index);
            }
            if !operand.rungs.is_empty() {
                let key = format!("{own}:{side}:chosen");
                let found = named(key, LevelRole::Chosen, chart.clone(), &operand.text);
                defs.step(
                    found,
                    LevelUnit::Number,
                    StepRead::Chosen(condition, index, left),
                );
                defs.of_part(&name, index);
            }
        }
        for (truth, role, word) in [
            (Truth::Holds, LevelRole::Holds, "holds"),
            (Truth::Live, LevelRole::Live, "live"),
        ] {
            let found = named(format!("{own}:{word}"), role, chart.clone(), &part.text);
            defs.step(
                found,
                LevelUnit::Bool,
                StepRead::Part(condition, index, truth),
            );
            defs.of_part(&name, index);
        }
    }
}

pub(super) fn momentum_defs(defs: &mut Defs, document: &Document) {
    if !matches!(document.entry, Entry::OverallMomentum { .. }) {
        return;
    }
    let chart = || LevelChart::Condition("entry:momentum".into());
    let combined = named(
        "entry:momentum:combined".into(),
        LevelRole::Combined,
        chart(),
        "combined premium",
    );
    defs.line(
        combined,
        LevelUnit::Paise,
        LevelClock::Second,
        LineRead::Combined,
    );
    let trigger = named(
        "entry:momentum:trigger".into(),
        LevelRole::Momentum,
        chart(),
        "momentum trigger",
    );
    defs.step(trigger, LevelUnit::Paise, StepRead::Trigger);
}
