use crate::whatif::cut::{Cut, cut};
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

fn every_end(timed: &Timed) -> impl Iterator<Item = u64> {
    (timed.hours.open + MINUTE..=timed.hours.close).step_by(MINUTE as usize)
}

fn index_of(day: &impl PlayedDay, timed: &Timed) -> Minutes {
    let open = timed.hours.open;
    let index = every_end(timed).filter_map(|ends| Some((ends, day.closes(ends).index?)));
    let opened = day.opened(open).map(|index| (open, index));
    Minutes::of_closes(index).opening(opened)
}

fn cut_then(day: &impl PlayedDay, timed: &Timed, index: &Minutes, ends: u64) -> Option<Cut> {
    let moment = timed.moment(index, ends)?;
    cut(&day.traded(timed.hours.open, ends)?, moment).ok()
}

pub fn cut_at(day: &impl PlayedDay, timed: &Timed, ends: u64) -> Option<Cut> {
    cut_then(day, timed, &index_of(day, timed), ends)
}

pub fn small_all_day(day: &impl PlayedDay, timed: &Timed) -> SmallSoFar {
    let left = every_end(timed).take_while(|ends| timed.clock.left(*ends) > 0.0);
    let until = left.last().unwrap_or(timed.hours.open);
    SmallSoFar::of(day, (timed, &index_of(day, timed)), until)
}

impl Smiles {
    pub fn of(day: &impl PlayedDay, timed: &Timed) -> Self {
        let (hours, index) = (timed.hours, index_of(day, timed));
        let read = |ends: u64| {
            let cut = cut_then(day, timed, &index, ends)?;
            Some(Stood {
                height: cut.height,
                tilt: cut.tilt,
            })
        };
        Self {
            minutes: std::iter::once(None)
                .chain(every_end(timed).map(read))
                .collect(),
            small: SmallSoFar::of(day, (timed, &index), hours.close),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/smiles.rs"]
mod tests;
