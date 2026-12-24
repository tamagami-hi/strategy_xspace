use super::book::Sim;
use time::Date;

#[derive(Debug, Clone, Default)]
pub(super) struct Cycle {
    pub(super) unpriced: bool,
    pub(super) unknown_days: Vec<Date>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct CycleDay {
    pub(super) unfilled: Vec<u16>,
    ends_unpriced: bool,
    starts_unknown: bool,
}

impl Sim<'_> {
    pub fn begin_cycle(&mut self) {
        if self.realised.is_none() {
            let held_today = !self.fills.is_empty() || !self.trades.is_empty();
            self.today.ends_unpriced |= held_today && self.cycle.unpriced;
            self.day_base = (!held_today).then_some(0);
            self.realised = Some(0);
        }
        self.today.starts_unknown = self.day_base.is_none();
        self.cycle = Cycle::default();
    }

    pub(super) fn lost_days(&mut self) -> Vec<Date> {
        let date = self.context.date;
        if self.cycle.unpriced || self.today.ends_unpriced {
            let mut lost = std::mem::take(&mut self.cycle.unknown_days);
            lost.push(date);
            return lost;
        }
        if !self.today.starts_unknown {
            self.cycle.unknown_days.push(date);
        }
        Vec::new()
    }
}
