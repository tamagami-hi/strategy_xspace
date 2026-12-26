const TERMS: usize = 4;
const TOO_ALIKE: f64 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub heights: f64,
    pub errors: f64,
    pub clock: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Back {
    pub off_by: f64,
    pub a_fall_adds: f64,
    pub a_rise_adds: f64,
    pub its_square_adds: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Days([[f64; TERMS + 1]; TERMS]);

impl Days {
    pub fn add(&mut self, count: f64, day: &Moved) {
        let size = day.heights;
        let terms = [1.0, (-size).max(0.0), size.max(0.0), size * size];
        for (row, term) in self.0.iter_mut().zip(terms) {
            for (cell, other) in row.iter_mut().zip(terms) {
                *cell += count * day.clock * term * other;
            }
            row[TERMS] += count * day.errors * term;
        }
    }

    pub fn over_all(&self) -> Option<f64> {
        let [first, ..] = self.0;
        (first[0] > 0.0).then(|| first[TERMS] / first[0])
    }

    pub fn back(self) -> Option<Back> {
        let whole = self.0;
        let mut left = whole;
        for at in 0..TERMS {
            let lead = left[at];
            if lead[at] <= TOO_ALIKE * whole[at][at] {
                return None;
            }
            for (_, row) in left
                .iter_mut()
                .enumerate()
                .filter(|(other, _)| *other != at)
            {
                let share = row[at] / lead[at];
                for (cell, own) in row.iter_mut().zip(lead) {
                    *cell -= share * own;
                }
            }
        }
        let found = |at: usize| left[at][TERMS] / left[at][at];
        Some(Back {
            off_by: found(0),
            a_fall_adds: found(1),
            a_rise_adds: found(2),
            its_square_adds: found(3),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/back.rs"]
mod tests;
