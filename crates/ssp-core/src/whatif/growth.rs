use serde::{Deserialize, Serialize};

const PARTS_OF_ONE: f64 = 10_000.0;
pub const PLACES: [f64; 12] = [
    -4.0, -3.0, -2.0, -1.5, -1.0, -0.5, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0,
];
pub(super) const BELOW: usize = PLACES.len() / 2;
const ONE_MOVE_AWAY: [usize; 2] = [4, 7];

pub type AtPlaces = [f64; PLACES.len()];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    pub level: AtPlaces,
    pub gain: AtPlaces,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Grows {
    level: [i32; PLACES.len()],
    gain: [i32; PLACES.len()],
}

impl Grows {
    pub fn of(growth: Growth) -> Self {
        let parts = |values: AtPlaces| values.map(|value| (value * PARTS_OF_ONE).round() as i32);
        Self {
            level: parts(growth.level),
            gain: parts(growth.gain),
        }
    }

    pub fn growth(self) -> Growth {
        let whole = |parts: [i32; PLACES.len()]| parts.map(|part| f64::from(part) / PARTS_OF_ONE);
        Growth {
            level: whole(self.level),
            gain: whole(self.gain),
        }
    }
}

pub fn gone(left: f64) -> f64 {
    -left.ln()
}

impl Growth {
    pub(super) const ONE_AT_A_PLACE: [Self; PLACES.len()] = {
        let nothing = Self {
            level: [0.0; PLACES.len()],
            gain: [0.0; PLACES.len()],
        };
        let mut each = [nothing; PLACES.len()];
        let mut place = 0;
        while place < PLACES.len() {
            each[place].gain[place] = 1.0;
            place += 1;
        }
        each
    };

    fn at(&self, place: usize, gone: f64) -> f64 {
        self.level[place] + self.gain[place] * gone
    }

    pub(super) fn above(&self, heights: f64, gone: f64) -> f64 {
        let beyond = PLACES.partition_point(|place| *place < heights);
        let share = |from: f64, to: f64| (heights - from) / (to - from);
        match beyond {
            0 => self.at(0, gone),
            at if at == PLACES.len() => self.at(at - 1, gone),
            BELOW if heights < 0.0 => self.at(BELOW - 1, gone) * heights / PLACES[BELOW - 1],
            BELOW => self.at(BELOW, gone) * heights / PLACES[BELOW],
            at => {
                let (low, high) = (self.at(at - 1, gone), self.at(at, gone));
                low + share(PLACES[at - 1], PLACES[at]) * (high - low)
            }
        }
    }

    pub(super) fn one_move_away(&self, gone: f64) -> f64 {
        let [down, up] = ONE_MOVE_AWAY.map(|place| self.at(place, gone));
        1.0 + (down + up) / 2.0
    }

    pub fn gained(&self, height: f64, (then, later): (f64, f64), x: f64) -> f64 {
        let lower = height * self.one_move_away(then) / self.one_move_away(later);
        let usual = |height: f64, gone: f64| height * (1.0 + self.above(x / height, gone));
        usual(lower, later) - usual(height, then)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/growth.rs"]
pub(crate) mod tests;
