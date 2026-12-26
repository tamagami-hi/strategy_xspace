pub const HOUR: usize = 60;
const FIRST: usize = 90;
const EVERY: usize = 30;

pub const AFTER: [&str; 3] = ["a_fall", "a_quiet_hour", "a_rise"];
pub const FALL: usize = 0;
pub const QUIET: usize = 1;
pub const RISE: usize = 2;

pub type Sums = [(f64, f64); AFTER.len()];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HoursAfter {
    pub every: Sums,
    pub at_a_join: Sums,
}

impl HoursAfter {
    pub fn add(
        &mut self,
        logs: &[f64],
        (from, joins): (usize, &[usize]),
        usual: impl Fn(usize, usize) -> f64,
    ) {
        for at in (FIRST..).step_by(EVERY) {
            let Some(place) = at.checked_sub(from + HOUR) else {
                continue;
            };
            let Some(hours) = logs.get(place..=place + 2 * HOUR) else {
                return;
            };
            let moved = (hours[HOUR] - hours[0]) / usual(at - HOUR, at);
            let after = match moved {
                moved if moved <= -1.0 => FALL,
                moved if moved >= 1.0 => RISE,
                _ => QUIET,
            };
            let squares = hours[HOUR..]
                .windows(2)
                .map(|two| (two[1] - two[0]).powi(2));
            let size = squares.sum::<f64>().sqrt() / usual(at, at + HOUR);
            let join = joins.contains(&at);
            for (sums, counts) in [(&mut self.every, true), (&mut self.at_a_join, join)] {
                if counts {
                    sums[after].0 += size;
                    sums[after].1 += 1.0;
                }
            }
        }
    }

    pub fn joined(self, other: &Self, times: f64) -> Self {
        let both = |of: Sums, other: Sums| {
            std::array::from_fn(|at| {
                let ((sum, count), (more, others)) = (of[at], other[at]);
                (sum + times * more, count + times * others)
            })
        };
        Self {
            every: both(self.every, other.every),
            at_a_join: both(self.at_a_join, other.at_a_join),
        }
    }
}

pub fn beside(sums: &Sums) -> [f64; AFTER.len()] {
    let size = |of: usize| sums[of].0 / sums[of].1;
    [
        size(FALL) / size(QUIET),
        size(RISE) / size(QUIET),
        size(FALL) / size(RISE),
    ]
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/hours_after.rs"]
mod tests;
