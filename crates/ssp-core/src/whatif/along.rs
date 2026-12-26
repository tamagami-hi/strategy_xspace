use crate::whatif::between::rule_after;
use crate::whatif::errors::Dialled;
use crate::whatif::form::{Group, Way};
use crate::whatif::growth::{Growth, gone};
use crate::whatif::rules::{Dials, Rule, SLOPE};

const NOTHING: f64 = 0.0;
const ONE_DAY: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Told {
    keeps: f64,
    grown: f64,
    answer: f64,
    more: f64,
    along: f64,
    leans: bool,
}

fn dials(rule: Rule) -> Option<Dials> {
    match rule {
        Rule::Moves | Rule::Keeps => None,
        Rule::Blend(dials) | Rule::Height(dials) | Rule::Slope(dials) => Some(dials),
    }
}

impl Told {
    pub fn after(
        minutes: f64,
        dialled: &dyn Dialled,
        (group, way): (Group, Way),
        vix: f64,
        (then, now): (f64, f64),
    ) -> Option<Self> {
        let told = |usual_days| rule_after(minutes, dialled, (group, way), (vix, usual_days));
        let rule = told(NOTHING)?;
        let Dials { alone, answer } = dials(rule)?;
        let grows = dials(told(ONE_DAY)?)?.answer - answer;
        let (along, leans) = match rule {
            Rule::Slope(_) => (-SLOPE / then.sqrt(), false),
            Rule::Blend(_) => ((now / then).sqrt().powf(alone.time) / now.sqrt(), true),
            _ => (1.0 / then.sqrt(), true),
        };
        let by_time = (gone(then), gone(now));
        let gained = |bend: Growth| bend.gained(1.0, by_time, 0.0);
        Some(Self {
            keeps: 1.0 + alone.bend.map_or(0.0, gained),
            grown: alone.grown(then - now),
            answer,
            more: grows,
            along,
            leans,
        })
    }

    pub fn stands(
        told: &[Self; Way::ALL.len()],
        (began, by): (f64, f64),
        (tilt, movement): (f64, f64),
        own: f64,
    ) -> (f64, f64) {
        let told = &told[Way::of(0.0, movement) as usize];
        let height = told.height(began, tilt, movement) * own;
        (height, by * told.grown() * own)
    }

    pub fn grown(&self) -> f64 {
        self.grown
    }

    pub fn height(&self, height: f64, tilt: f64, movement: f64) -> f64 {
        let answer = self.answer + self.more * movement.abs() / height;
        let by = if self.leans { tilt } else { 1.0 };
        (height * self.keeps + answer * by * self.along * movement) * self.grown
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/along.rs"]
pub(crate) mod tests;
