use crate::whatif::errors::Dialled;
use crate::whatif::form::{After, Group, Key, Way};
use crate::whatif::rules::{Alone, Rule};

const MEASURED: [(After, f64); 5] = [
    (After::One, 1.0),
    (After::Five, 5.0),
    (After::Fifteen, 15.0),
    (After::Sixty, 60.0),
    (After::Long, 135.0),
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct At {
    alone: Alone,
    answer: f64,
}

pub fn rule_after(
    minutes: f64,
    dialled: &dyn Dialled,
    (group, way): (Group, Way),
    (vix, usual_days): (f64, f64),
) -> Option<Rule> {
    let above = MEASURED
        .iter()
        .position(|(_, measured)| *measured >= minutes)?;
    let read = |at: usize| {
        let after = MEASURED[at].0;
        let key = Key { after, group, way };
        Some(At {
            alone: dialled.alone(key)?,
            answer: dialled.dial(key)?.at(vix, usual_days),
        })
    };
    let high = read(above)?;
    if above == 0 || MEASURED[above].1 == minutes {
        return Some(dialled.shape().timed(high.alone, high.answer));
    }
    let low = read(above - 1)?;
    let (from, to) = (MEASURED[above - 1].1, MEASURED[above].1);
    let share = (minutes - from) / (to - from);
    let line = |low: f64, high: f64| low + share * (high - low);
    let alone = Alone {
        time: line(low.alone.time, high.alone.time),
        drift: line(low.alone.drift, high.alone.drift),
        bend: high.alone.bend,
    };
    let answer = line(low.answer, high.answer);
    Some(dialled.shape().timed(alone, answer))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/between.rs"]
pub(crate) mod tests;
