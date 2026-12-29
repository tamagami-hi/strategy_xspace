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

    fn standing(&self, gone: f64) -> AtPlaces {
        std::array::from_fn(|place| self.level[place] + self.gain[place] * gone)
    }

    pub(super) fn above(&self, heights: f64, gone: f64) -> f64 {
        above(&self.standing(gone), heights)
    }

    pub(super) fn one_move_away(&self, gone: f64) -> f64 {
        one_move_away(&self.standing(gone))
    }

    pub fn between(&self, height: f64, (then, later): (f64, f64)) -> Gained {
        let [then, later] = [then, later].map(|gone| self.standing(gone));
        Gained {
            height,
            lower: height * one_move_away(&then) / one_move_away(&later),
            then,
            later,
        }
    }

    pub fn gained(&self, height: f64, by: (f64, f64), x: f64) -> f64 {
        self.between(height, by).at(x)
    }
}

fn above(places: &AtPlaces, heights: f64) -> f64 {
    let beyond = PLACES.partition_point(|place| *place < heights);
    let share = |from: f64, to: f64| (heights - from) / (to - from);
    match beyond {
        0 => places[0],
        at if at == PLACES.len() => places[at - 1],
        BELOW if heights < 0.0 => places[BELOW - 1] * heights / PLACES[BELOW - 1],
        BELOW => places[BELOW] * heights / PLACES[BELOW],
        at => {
            let (low, high) = (places[at - 1], places[at]);
            low + share(PLACES[at - 1], PLACES[at]) * (high - low)
        }
    }
}

fn one_move_away(places: &AtPlaces) -> f64 {
    let [down, up] = ONE_MOVE_AWAY.map(|place| places[place]);
    1.0 + (down + up) / 2.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gained {
    height: f64,
    lower: f64,
    then: AtPlaces,
    later: AtPlaces,
}

impl Gained {
    pub fn at(&self, x: f64) -> f64 {
        let usual = |height: f64, places| height * (1.0 + above(places, x / height));
        usual(self.lower, &self.later) - usual(self.height, &self.then)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/growth.rs"]
pub(crate) mod tests;
