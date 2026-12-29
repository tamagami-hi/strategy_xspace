use crate::replay::whatif::engine::rule_of;
use crate::replay::whatif::installed::Installed;
use crate::replay::whatif::setting::Setting;
use ssp_core::whatif::alike::LEAST_PAST_DAYS;
use ssp_core::whatif::known::Known;
use ssp_core::whatif::paths::{Paths, onward};

pub fn onward_from(
    installed: &Installed,
    setting: &Setting,
    known: &Known,
    (kept, wanted): (&Paths, &[usize]),
) -> Option<Paths> {
    let rule = rule_of(installed, known).ok()?;
    let which = (kept, wanted, LEAST_PAST_DAYS);
    (!wanted.is_empty()).then(|| onward(known, &setting.start.behind, &rule, which).ok())?
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/onward.rs"]
mod tests;
