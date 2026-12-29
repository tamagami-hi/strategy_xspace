use crate::whatif::redraw::drawn;
use std::collections::BTreeMap;
use time::Date;

pub const REDRAWS: usize = 2_000;
const SEED: u64 = 0x5E34_2026_1229;
const A_SIDE: usize = 50;

pub struct ByWeek {
    of_the_day: Vec<usize>,
    pub weeks: usize,
}

impl ByWeek {
    pub fn of(dates: impl IntoIterator<Item = Date>) -> Self {
        let mut weeks = BTreeMap::new();
        let of_the_day = dates.into_iter().map(|date| {
            let (year, week, _) = date.to_iso_week_date();
            let next = weeks.len();
            *weeks.entry((year, week)).or_insert(next)
        });
        Self {
            of_the_day: of_the_day.collect(),
            weeks: weeks.len(),
        }
    }

    pub fn sums(&self, values: &[f64]) -> Vec<f64> {
        let mut sums = vec![0.0; self.weeks];
        for (week, value) in self.of_the_day.iter().zip(values) {
            sums[*week] += value;
        }
        sums
    }

    pub fn redrawn<const N: usize>(&self, values: [&[f64]; N]) -> Vec<[f64; N]> {
        let sums = values.map(|values| self.sums(values));
        let mut found = Vec::with_capacity(REDRAWS);
        drawn(self.weeks, REDRAWS, SEED, |counts| {
            found.push(std::array::from_fn(|of| {
                let each = counts.iter().zip(&sums[of]);
                each.map(|(count, sum)| f64::from(*count) * sum).sum()
            }));
        });
        found
    }

    pub fn share_above_nothing(&self, values: &[f64]) -> Option<f64> {
        let found = self.redrawn([values]);
        let above = found.iter().filter(|[sum]| *sum > 0.0).count();
        (!found.is_empty()).then(|| above as f64 / found.len() as f64)
    }
}

pub fn middle_98(mut values: Vec<f64>) -> Option<[f64; 2]> {
    values.sort_by(f64::total_cmp);
    let cut = values.len() / (2 * A_SIDE);
    let low = values.get(cut)?;
    let high = values.get(values.len() - 1 - cut)?;
    Some([*low, *high])
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/by_week.rs"]
mod tests;
