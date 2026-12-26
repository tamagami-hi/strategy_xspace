use crate::whatif::after_report::Outcome;
use crate::whatif::form::Way;
use crate::whatif::judge::JUDGED_WITHIN;
use crate::whatif::peak::{Peak, Untold};
use serde_json::{Map, Value, json};

const MILLIS: u64 = 1000;
const PERCENT: f64 = 100.0;
const NO_INDEX: &str = "no_index";
const NOT_JUDGED: &str = "peak_not_judged_yet";
const FAILED: &str = "peak_failed";

pub type Sides = [Option<Outcome>; Way::ALL.len()];

fn shown<T>(found: Result<T, Untold>, withheld: Option<&'static str>) -> Result<T, &'static str> {
    match withheld {
        Some(reason) => Err(reason),
        None => found.map_err(Untold::name),
    }
}

impl Peak {
    fn withheld(&self, sides: Sides) -> Option<&'static str> {
        let judged = sides[self.way as usize].filter(|_| !self.both_sides);
        match judged {
            Some(Outcome::Passed) => None,
            Some(Outcome::Failed) => Some(FAILED),
            Some(Outcome::TooFewDays) | None => Some(NOT_JUDGED),
        }
    }

    pub fn answer(&self, sides: Sides) -> Value {
        self.told(self.withheld(sides))
    }

    pub fn untested(&self) -> Value {
        self.told(None)
    }

    fn told(&self, withheld: Option<&'static str>) -> Value {
        let again = shown(self.again, withheld);
        let went = shown(self.went, withheld);
        let then = self.index_then_paise.ok_or(NO_INDEX);
        let reasons = [
            ("highest.spot", then.err()),
            ("level_to_see_it_again", again.err()),
            ("moves_still", again.err()),
            ("went", went.err()),
        ];
        let missing = reasons.into_iter().filter_map(|(name, reason)| {
            let reason = reason?;
            Some((name.to_string(), json!(reason)))
        });
        json!({
            "since_ts": self.since * MILLIS,
            "way": self.way.name(),
            "highest": {
                "paise": self.highest.paise,
                "ts": self.highest.second * MILLIS,
                "spot_paise": self.index_then_paise,
            },
            "days_highest": {
                "paise": self.days_highest.paise,
                "ts": self.days_highest.second * MILLIS,
            },
            "level_to_see_it_again_paise": again.ok().map(|again| again.level_paise),
            "moves_still_paise": again.ok().map(|again| again.still_paise),
            "measured_as_far_percent": JUDGED_WITHIN * PERCENT,
            "went": went.ok().map(|went| json!({
                "index_paise": went.index_paise,
                "time_paise": went.time_paise,
                "cooled_paise": went.cooled_paise,
            })),
            "missing": missing.collect::<Map<String, Value>>(),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/peak_answer.rs"]
mod tests;
