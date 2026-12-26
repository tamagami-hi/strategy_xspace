use crate::whatif::cloud::Columns;
use crate::whatif::halt::Halts;
use crate::whatif::known::Known;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;

const GONE_AFTER: usize = 15;

#[derive(Debug, Clone, PartialEq)]
pub struct RealWay {
    levels: Vec<f32>,
    pub bridged: usize,
    pub ended: Option<usize>,
}

impl RealWay {
    pub fn of(known: &Known, day: &impl PlayedDay) -> Self {
        let halts = Halts::of(known);
        let minutes = ((known.hours().close - known.second()) / MINUTE) as usize;
        let mut way = Self {
            levels: vec![known.cut().moment.index as f32],
            bridged: 0,
            ended: None,
        };
        let mut without = 0;
        for minute in 1..=minutes {
            let told = day.closes(known.second() + minute as u64 * MINUTE).index;
            without = if told.is_some() { 0 } else { without + 1 };
            way.bridged += without.min(1);
            let last = way.levels[minute - 1];
            way.levels.push(told.map_or(last, |level| level as f32));
            let stopped =
                told.is_some_and(|level| halts.stop(level, known.minute() + minute as u16));
            if stopped || without > GONE_AFTER {
                let ended = minute - without;
                way.ended = Some(ended);
                way.bridged -= without;
                way.levels.truncate(ended + 1);
                way.levels.resize(minutes + 1, f32::NAN);
                break;
            }
        }
        way
    }

    pub fn along(levels: Vec<f32>) -> Self {
        let ended = levels.iter().position(|level| level.is_nan());
        Self {
            levels,
            bridged: 0,
            ended: ended.map(|after| after - 1),
        }
    }

    pub fn column(&self) -> Columns<'_> {
        Columns::of(1, &self.levels)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moves {
    pub ranked: Vec<f64>,
    pub moved: Vec<f64>,
}

pub fn moves(columns: &Columns<'_>, minute: usize) -> Moves {
    let from = columns.at(0);
    let of = |path: usize| {
        let known = (0..=minute).rev().map(|at| columns.at(at)[path]);
        let mut known = known.enumerate().filter(|(_, level)| !level.is_nan());
        let Some((since, level)) = known.next() else {
            return (f64::NAN, f64::NAN);
        };
        let moved = (f64::from(level) / f64::from(from[path])).ln();
        match since {
            0 => (moved, moved),
            _ if moved < 0.0 => (f64::NEG_INFINITY, moved),
            _ => (f64::INFINITY, moved),
        }
    };
    let (ranked, moved) = (0..columns.paths()).map(of).unzip();
    Moves { ranked, moved }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/real_way.rs"]
mod tests;
