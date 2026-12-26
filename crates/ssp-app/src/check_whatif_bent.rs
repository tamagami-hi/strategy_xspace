use crate::check_whatif_exam::chosen;
use crate::cli_whatif::BentArgs;
use serde_json::Value;
use ssp_core::whatif::bends_beside::{DayBeside, beside, beside_json};
use ssp_core::whatif::bends_read::Bends;
use ssp_core::whatif::days::FreeDay;
use ssp_core::whatif::form::Form;
use ssp_core::whatif::held::Held;
use ssp_core::whatif::measure::Setting;
use ssp_core::whatif::rule::ChosenRule;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::versions::Version;
use std::path::Path;

pub(crate) const BESIDE: &str = "beside_the_rule_named";

pub(crate) struct Bent {
    pub(crate) bends: Bends,
    pub(crate) form: Form,
    pub(crate) rule: ChosenRule,
    pub(crate) rule_sha256: String,
}

fn named(path: &Path, error: String) -> String {
    format!("{}: {error}", path.display())
}

pub(crate) fn bends_in(path: &Path) -> Result<Bends, String> {
    let bytes = std::fs::read(path).map_err(|error| named(path, error.to_string()))?;
    Bends::parse(&bytes).map_err(|error| named(path, error))
}

pub(crate) fn bent_rule(args: &BentArgs) -> Result<Bent, String> {
    let bends = bends_in(&args.bends)?;
    let chosen = chosen(&args.rule)?;
    match chosen.rule.bends_sha256 {
        Some(_) => Err(named(
            &args.rule,
            "it bends already; the form is taken from the rule that does not".to_string(),
        )),
        None => Ok(Bent {
            bends,
            form: chosen.rule.form,
            rule: chosen.rule,
            rule_sha256: chosen.sha256,
        }),
    }
}

impl Bent {
    pub(crate) fn beside_today(
        &self,
        (made, setting): (&Version, &Setting),
        held: &Held<'_>,
        days: &[FreeDay],
    ) -> Value {
        let near = days.iter().map(|day| (day, day.day()));
        let near = near.filter_map(|(day, of)| {
            let year = of.date.year();
            self.bends.growth(year, of.days_left).map(|_| (day, year))
        });
        let near: Vec<(&FreeDay, i32)> = near.collect();
        let start_every = setting.numbers.start_every;
        let read = spread(setting.threads, &near, |(day, year)| {
            let (today, bent) = (self.rule.for_year(*year)?, made.for_year(*year)?);
            let judged = held.judged(*day).ok()?;
            Some(beside(&judged, start_every, [&today, &bent]))
        });
        let read: Vec<DayBeside> = read.into_iter().flatten().collect();
        beside_json(&read, setting.numbers.redraws)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_bent.rs"]
pub(crate) mod tests;
