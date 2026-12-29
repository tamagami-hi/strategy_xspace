use crate::whatif::behind::{Behind, Run, runs};
use crate::whatif::clock::averaged_window;
use crate::whatif::days::Index;
use crate::whatif::monthly::is_monthly;
use crate::whatif::past_table::PastTable;
use crate::whatif::spot::MINUTE;
use crate::whatif::then::Then;

const HALF_TRUSTED_AT: f64 = 30.0;
const ITS_OWN_DICE: usize = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct LastHalf {
    pub from: usize,
    pub monthly_days: usize,
    pub livelier: f64,
    every: Vec<Then>,
}

#[derive(Default)]
struct Mean {
    sum: f64,
    days: usize,
}

impl Mean {
    fn add(&mut self, value: f64) {
        self.sum += value;
        self.days += 1;
    }

    fn of(&self) -> f64 {
        self.sum / self.days as f64
    }
}

pub fn livelier(times: f64, monthly_days: usize) -> f64 {
    let days = monthly_days as f64;
    match monthly_days {
        0 => 1.0,
        _ => times.powf(days / (days + HALF_TRUSTED_AT)),
    }
}

impl LastHalf {
    pub(super) fn of(
        behind: &Behind,
        open: u64,
        (index, table): (Index, &PastTable),
    ) -> Option<Self> {
        let day = behind.day();
        if day.days_left != 0 || is_monthly(index, day.expiry) != Some(true) {
            return None;
        }
        let (opens, _) = averaged_window(day.expiry)?;
        let from = ((opens - open) / MINUTE) as usize;
        let whole = (from, behind.close());
        let (mut every, mut all, mut monthly) = (Vec::new(), Mean::default(), Mean::default());
        for (place, then) in table.days_before(behind.as_of).enumerate() {
            let Some(came) = behind.came_over_said(place, whole) else {
                continue;
            };
            every.push(Then::unread(place));
            all.add(came);
            if then.days_left() == 0 && is_monthly(index, then.expiry()) == Some(true) {
                monthly.add(came);
            }
        }
        Some(Self {
            from,
            monthly_days: monthly.days,
            livelier: livelier(monthly.of() / all.of(), monthly.days),
            every,
        })
    }
}

impl Behind {
    fn in_the_last_half(&self, run: Run) -> Option<&LastHalf> {
        self.last_half.as_ref().filter(|half| run.from >= half.from)
    }

    pub fn runs(&self, from: usize) -> Vec<Run> {
        let mut cut = runs(from, self.close(), self.form.run);
        if let Some(half) = &self.last_half {
            cut.retain(|run| run.from < half.from);
            if let Some(last) = cut.last_mut() {
                last.to = last.to.min(half.from);
            }
            cut.push(Run {
                from: from.max(half.from),
                to: self.close(),
            });
        }
        cut
    }

    pub fn lenders(&self, run: Run) -> &[Then] {
        let half = self.in_the_last_half(run);
        let whole = match self.form.every_day {
            true => &self.every,
            false => self.alike(),
        };
        half.map_or(whole, |half| &half.every)
    }

    pub fn tellers(&self, run: Run) -> Option<&[Then]> {
        let apart = self.form.every_day && self.in_the_last_half(run).is_none();
        apart.then(|| self.alike())
    }

    pub fn whose_smile(&self, run: Run) -> &[Then] {
        self.tellers(run).unwrap_or_else(|| self.lenders(run))
    }

    pub fn livelier(&self, run: Run) -> f64 {
        let half = self.in_the_last_half(run);
        half.map_or(1.0, |half| half.livelier)
    }

    pub fn dice_of(&self, run: Run) -> usize {
        match self.in_the_last_half(run) {
            Some(_) => ITS_OWN_DICE,
            None => run.from / self.form.run,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/last_half.rs"]
pub(crate) mod tests;
