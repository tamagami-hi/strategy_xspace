use super::document::{Document, Entry};
use super::issue::{Code, Pointer};

const CHOSEN: &str = "one_at_a_time chooses every open itself";

pub(super) fn one_at_a_time_rules(
    document: &Document,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    if document.one_at_a_time.is_none() {
        return;
    }
    let root = Pointer::root();
    let legs = root.key("legs");
    for (index, leg) in document.legs.iter().enumerate() {
        if leg.reentry.is_some() {
            let message = format!("{CHOSEN}, so a leg has no re-entry of its own");
            error(Code::Type, legs.index(index).key("reentry"), &message);
        }
        if leg.momentum.is_some() {
            let message = format!("{CHOSEN}, so a leg waits for no momentum of its own");
            error(Code::Type, legs.index(index).key("momentum"), &message);
        }
    }
    if !document.lazy_legs.is_empty() {
        let message = format!("{CHOSEN}, so there are no lazy legs");
        error(Code::Type, root.key("lazy_legs"), &message);
    }
    if document.entry != Entry::AtTime {
        let message = format!("{CHOSEN}, so the entry is at_time, at a time or within a range");
        error(Code::Type, root.key("entry"), &message);
    }
    if document.overall_reentry.is_some() {
        let message = format!("{CHOSEN}, so there is no overall re-entry");
        error(Code::Type, root.key("overall_reentry"), &message);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/one_at_a_time.rs"]
mod tests;
