use crate::whatif::known::Known;

const LIMITS: [f64; 3] = [0.10, 0.15, 0.20];
const FIRST_ENDS: u16 = 14 * 60 + 30;
const TICK: f64 = 0.05;
const LEAST: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halts {
    evening: f64,
    passed: usize,
}

impl Halts {
    pub fn of(known: &Known) -> Self {
        let evening = known.evening().index;
        let until = known.index().within(known.hours().open, known.second());
        let levels: Vec<f64> = until.map(|(_, level)| level).collect();
        let had = |limit: &&f64| levels.iter().any(|level| reaches(evening, **limit, *level));
        Self {
            evening,
            passed: LIMITS.iter().filter(had).count(),
        }
    }

    pub fn stop(&self, level: f64, minute: u16) -> bool {
        let ahead = LIMITS.iter().enumerate().skip(self.passed);
        let mut reached = ahead.filter(|(_, limit)| reaches(self.evening, **limit, level));
        reached.any(|(at, _)| at > 0 || minute <= FIRST_ENDS)
    }
}

fn reaches(evening: f64, limit: f64, level: f64) -> bool {
    let to_the_tick = |share: f64| (evening * share / TICK).round() * TICK;
    let (below, above) = (to_the_tick(1.0 - limit), to_the_tick(1.0 + limit));
    level <= below + LEAST || level >= above - LEAST
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/halt.rs"]
mod tests;
