use serde_json::Value;
use ssp_core::whatif::days::FreeDay;
use ssp_core::whatif::followed::{that_follow, that_follow_json};
use ssp_core::whatif::held::Held;
use ssp_core::whatif::measure::Setting;
use ssp_core::whatif::report::Events;
use ssp_core::whatif::versions::Version;

pub(crate) const FOLLOW: &str = "numbers_that_follow_the_days";
pub(crate) const MAY: &str = "may_take_the_rule_s_place";

pub(crate) fn following(
    standing: &Version,
    (held, days): (&Held<'_>, &[FreeDay]),
    setting: &Setting,
    events: &Events,
) -> Value {
    let read = |day: &FreeDay| held.judged(day);
    let found = that_follow(standing, held.trading(), days, setting, read);
    that_follow_json(&found, events)
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_follow.rs"]
mod tests;
