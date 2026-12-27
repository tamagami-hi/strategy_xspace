use super::Session;
use crate::replay::step_day::StepDay;
use crate::replay::whatif::{NotSet, Real, RealAsked, WhatIfAsked};

impl<D: StepDay> Session<'_, D> {
    pub(in crate::replay) fn real(&self, asked: &RealAsked) -> Option<Real> {
        self.what_if.real(asked, self.replay.second())
    }

    pub(in crate::replay) fn what_if_asked(&mut self, asked: WhatIfAsked) -> Result<u64, NotSet> {
        let WhatIfAsked::Set { asked, drawer } = asked else {
            self.what_if.put_down();
            return Ok(0);
        };
        let manual = self.manual.as_ref().ok_or(NotSet::FollowsAStrategy)?;
        if !manual.book_at(self.replay.last()).legs().is_empty() {
            return Err(NotSet::HasOrders);
        }
        self.what_if.set((asked, drawer), self.replay.second())
    }

    pub(in crate::replay) fn has_what_if_news(&self) -> bool {
        self.what_if.has_news()
    }
}
