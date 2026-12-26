use crate::whatif::cut::cut;
use crate::whatif::judge::Timed;
use crate::whatif::known::SmallSoFar;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::{MINUTE, Minutes};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stood {
    pub height: f64,
    pub tilt: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Smiles {
    pub minutes: Vec<Option<Stood>>,
    pub small: SmallSoFar,
}

impl Smiles {
    pub fn of(day: &impl PlayedDay, timed: &Timed) -> Self {
        let hours = timed.hours;
        let ends = || (hours.open + MINUTE..=hours.close).step_by(MINUTE as usize);
        let index = ends().filter_map(|ends| Some((ends, day.closes(ends).index?)));
        let opened = day.opened(hours.open).map(|index| (hours.open, index));
        let index = Minutes::of_closes(index).opening(opened);
        let read = |ends: u64| {
            let moment = timed.moment(&index, ends)?;
            let cut = cut(&day.traded(hours.open, ends)?, moment).ok()?;
            Some(Stood {
                height: cut.height,
                tilt: cut.tilt,
            })
        };
        Self {
            minutes: std::iter::once(None).chain(ends().map(read)).collect(),
            small: SmallSoFar::of(day, (timed, &index), hours.close),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/smiles.rs"]
mod tests;
