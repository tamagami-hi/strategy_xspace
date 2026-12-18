use super::document::{
    BreakoutKind, BreakoutSide, BreakoutSource, Buffer, CheckOn, Document, Entry, EntrySide,
    EntryTime, OnUnresolvedLeg, RangeBreakout, SelectionPrice,
};
use super::hedge::hedges;
use super::issue::{Code, Pointer};
use super::validate::{MTM_STOP_ABOVE_ZERO, mtm_stop_above_zero, premium_not_above_zero};

pub(super) fn entry_rules(document: &Document, error: &mut impl FnMut(Code, Pointer, &str)) {
    if document.entry == Entry::AtTime {
        return;
    }
    let root = Pointer::root().key("entry");
    if matches!(document.timing.entry, EntryTime::At(_)) {
        let message = "a waiting entry needs timing.entry's between, not at";
        error(Code::EntryWindow, root.clone(), message);
    }
    let legs = Pointer::root().key("legs");
    for (index, leg) in document.legs.iter().enumerate() {
        if leg.momentum.is_some() {
            let message = "a leg's momentum and this entry are two entries";
            error(Code::EntryKind, legs.index(index).key("momentum"), message);
        }
    }
    if let Entry::RangeBreakout(rule) = &document.entry {
        range_times(document, rule, &root, error);
        range_shape(document, rule, &root, error);
    }
    if let Entry::ConditionSides { sides, books, .. } = &document.entry {
        side_rules(document, sides, &root.key("sides"), error);
        if books.is_shared() {
            own_book_rules(sides, &root.key("sides"), error);
        }
        side_stop_rules(
            document,
            sides,
            books.is_shared(),
            &root.key("sides"),
            error,
        );
    }
}

fn side_stop_rules(
    document: &Document,
    sides: &[EntrySide],
    shared: bool,
    root: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    let owned = sides.iter().enumerate();
    for (at, stop) in owned.filter_map(|(at, side)| Some((at, side.stop_loss.as_ref()?))) {
        let path = root.index(at).key("stop_loss");
        if shared {
            let message = "a side's own stop_loss needs books per_side; with one shared book use overall_risk.stop_loss";
            error(Code::PerSideOnly, path.clone(), message);
        } else if sides.len() < 2 {
            let message = "a side's own stop_loss needs two sides or more; one side is judged by overall_risk.stop_loss";
            error(Code::PerSideOnly, path.clone(), message);
        }
        if document.overall_risk.is_none() {
            let message = "a side's own stop_loss replaces overall_risk.stop_loss, and there is no overall_risk to judge it";
            error(Code::Type, path.clone(), message);
        }
        if premium_not_above_zero(stop) {
            let message = "a percentage of the combined premium is above 0";
            error(Code::Type, path.key("value"), message);
        }
        if mtm_stop_above_zero(stop) {
            error(Code::Type, path.key("value_paise"), MTM_STOP_ABOVE_ZERO);
        }
    }
}

fn own_book_rules(
    sides: &[EntrySide],
    root: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    for (at, side) in sides.iter().enumerate() {
        let path = root.index(at);
        if side.max_entries.is_some() {
            let message = "a side's own max_entries needs books per_side; with one shared book max_entries counts every side";
            error(Code::PerSideOnly, path.key("max_entries"), message);
        }
        if !side.exit_conditions.is_empty() {
            let message = "a side's own exit_conditions need books per_side; with one shared book use the strategy's exit_conditions";
            error(Code::PerSideOnly, path.key("exit_conditions"), message);
        }
    }
}

fn side_rules(
    document: &Document,
    sides: &[EntrySide],
    root: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    if sides.is_empty() {
        error(
            Code::Type,
            root.clone(),
            "a sides entry has at least one side",
        );
    }
    let mut opened = vec![false; document.legs.len()];
    for (at, side) in sides.iter().enumerate() {
        let path = root.index(at).key("open");
        if side.open.is_empty() {
            error(Code::Type, path.clone(), "a side opens a leg");
        }
        for (index, id) in side.open.iter().enumerate() {
            match document.legs.iter().position(|leg| leg.id == *id) {
                None => {
                    let message = "a side opens a leg listed under legs, by its id; a lazy leg opens only on another leg's stop or target";
                    error(Code::LegId, path.index(index), message);
                }
                Some(leg) if opened[leg] => {
                    let message =
                        "this leg is already opened by a side named before; each leg has one side";
                    error(Code::LegTwoSides, path.index(index), message);
                }
                Some(leg) => opened[leg] = true,
            }
        }
    }
    let legs = Pointer::root().key("legs");
    for (index, _) in opened.iter().enumerate().filter(|(_, opened)| !**opened) {
        let message = "no side opens this leg; each leg has one side";
        error(Code::LegNoSide, legs.index(index), message);
    }
}

fn range_times(
    document: &Document,
    rule: &RangeBreakout,
    root: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    let (Some(start), Some(end)) = (rule.range_start.literal(), rule.range_end.literal()) else {
        return;
    };
    if start >= end {
        let message = "the range's start is not before its end";
        error(Code::TimeOrder, root.key("range_start"), message);
    }
    let session = document.session;
    if start < session.start || start >= session.end {
        let message = "the time is outside the session";
        error(Code::TimeOrder, root.key("range_start"), message);
    }
    if end <= session.start || end > session.end {
        let message = "the time is outside the session";
        error(Code::TimeOrder, root.key("range_end"), message);
    }
    if rule.kind == BreakoutKind::Intraday
        && let EntryTime::Between([entry_start, _]) = &document.timing.entry
        && entry_start.literal().is_some_and(|entry| entry < end)
    {
        let path = Pointer::root().key("timing").key("entry").key("between");
        let message = "a breakout's entry range starts at or after its range_end";
        error(Code::TimeOrder, path.index(0), message);
    }
}

fn range_shape(
    document: &Document,
    rule: &RangeBreakout,
    root: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    let known = |id: &str| document.every_leg().any(|leg| leg.id == id);
    match (rule.kind, &rule.range_days) {
        (BreakoutKind::Positional, None) => {
            let message = "a positional range takes its range_days";
            error(Code::Type, root.key("range_days"), message);
        }
        (BreakoutKind::Intraday | BreakoutKind::Btst, Some(_)) => {
            let message = "only a positional range takes range_days";
            error(Code::Type, root.key("range_days"), message);
        }
        _ => {}
    }
    if let BreakoutSource::Leg(id) = &rule.source {
        if !known(id) {
            let message = "source names a leg of the strategy";
            error(Code::LegId, root.key("source").key("leg"), message);
        }
        if rule.kind != BreakoutKind::Intraday {
            let message = "a leg's contract is resolved each day, so it cannot draw a past range";
            error(Code::Type, root.key("source"), message);
        }
    }
    for (key, opens, counts) in [
        ("on_high", &rule.on_high, rule.breakout != BreakoutSide::Low),
        ("on_low", &rule.on_low, rule.breakout != BreakoutSide::High),
    ] {
        let path = root.key(key).key("open");
        if counts && opens.open.is_empty() {
            error(Code::Type, path.clone(), "a side that counts opens a leg");
        }
        for (index, id) in opens.open.iter().enumerate() {
            if !known(id) {
                error(Code::LegId, path.index(index), "open names a leg");
            }
        }
    }
    if rule.check_on == CheckOn::Touch {
        let message = "a breakout counts on ltp or candle_close, not on a touch";
        error(Code::Type, root.key("check_on"), message);
    }
    if matches!(&rule.buffer, Buffer::Pct { value } if value.literal().is_some_and(|pct| pct.0 < 0))
    {
        let message = "a buffer is not negative";
        error(Code::Type, root.key("buffer").key("value"), message);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_sides.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_books.rs"]
mod book_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_side_stop.rs"]
mod side_stop_tests;

pub(super) fn decision_bar_rules(document: &Document, error: &mut impl FnMut(Code, Pointer, &str)) {
    let on_bars = document.timing.decide_on_bars.is_some();
    if on_bars && document.selection_price != SelectionPrice::Ltp {
        let path = Pointer::root().key("timing").key("decide_on_bars");
        let message = "a decision on bars reads each strike's bar close, a traded price, so selection_price is ltp";
        error(Code::Type, path, message);
    }
}

pub(super) fn skip_leg_hedges(document: &Document, error: &mut impl FnMut(Code, Pointer, &str)) {
    let hedges = hedges(document);
    if document.on_unresolved_leg != OnUnresolvedLeg::SkipLeg || hedges.is_empty() {
        return;
    }
    let message = format!(
        "skip_leg can open the sold legs of an entry without their hedge ({}); skip_day, or unfilled_entry_cancel_seconds, keeps them together",
        hedges.join(", ")
    );
    error(
        Code::SkipLegHedge,
        Pointer::root().key("on_unresolved_leg"),
        &message,
    );
}
