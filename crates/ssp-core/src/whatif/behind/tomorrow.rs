use crate::whatif::behind::Behind;
use crate::whatif::days::Day;
use crate::whatif::judge::{self, Timed};
use crate::whatif::known::NotKnown;
use crate::whatif::past_table::PastTable;
use crate::whatif::paths::over_night::NightThen;
use crate::whatif::size::{Lately, Stand};
use crate::whatif::walk::{FIRST_MOVE, Walk, Walks, squares};

const AT_THE_OPEN: usize = FIRST_MOVE - 1;

impl Behind {
    pub fn tomorrow(
        &self,
        (day, timed): (Day, &Timed),
        around: (&PastTable, &judge::Known<'_>),
        recent: &[Walk],
    ) -> Result<Self, NotKnown> {
        Self::as_known_on(self.as_of, (day, timed), around, recent, self.form)
    }

    pub(in crate::whatif) fn past_days(&self) -> &Walks {
        &self.walks
    }

    pub fn days_of(&self, night: &NightThen) -> Option<[&Walk; 2]> {
        let evening = self.walks.day_before(night.next)?;
        Some([evening, &self.walks.days()[night.next]])
    }

    pub fn lately_after(&self, today: &[f64]) -> Option<Lately> {
        let usual = self.formula.usual().between(0, today.len() - 1);
        let today = squares(today).last().copied()? / usual;
        let week = self.week.get(1..)?.iter().copied().chain([today]);
        Lately::of(&week.collect::<Vec<f64>>())
    }

    pub fn size_at_the_open(&self, vix: f64, lately: Option<Lately>) -> f64 {
        self.formula.size(&Stand {
            logs: &[0.0; FIRST_MOVE],
            at: AT_THE_OPEN,
            vix,
            lately,
        })
    }
}
