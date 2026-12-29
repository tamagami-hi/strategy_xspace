use super::{Behind, Then};
use crate::whatif::average::Moment;
use crate::whatif::clock::Clock;
use crate::whatif::judge;
use crate::whatif::past_table::PastTable;
use crate::whatif::size::{SHORTEST_LEFT, SizeFormula, Stand};
use crate::whatif::spot::{Hours, MINUTE, Minutes};
use crate::whatif::walk::Walk;
use time::Date;

impl Behind {
    pub(super) fn stands<'a>(&self, logs: &'a [f64], at: usize, vix: f64) -> Stand<'a> {
        let lately = self.lately;
        Stand {
            logs,
            at,
            vix,
            lately,
        }
    }

    pub(super) fn stand_of(&self, walk: usize, at: usize) -> Option<Stand<'_>> {
        let week = self.walks.week_before(walk);
        let lately = week.and_then(|week| self.formula.usual().lately(week));
        if self.knows_lately() && lately.is_none() {
            return None;
        }
        let walk = &self.walks.days()[walk];
        Some(Stand {
            logs: walk.logs(),
            at,
            vix: walk.vix(at)?,
            lately,
        })
    }

    pub fn rest_of_the_day(&self, from: usize) -> Option<SizeFormula> {
        let left = Some(self.close() - from).filter(|left| *left >= SHORTEST_LEFT)?;
        SizeFormula::made(&self.walks, left, self.knows_lately())
    }

    pub fn expected(&self, rest: &SizeFormula, walk: &Walk, vix: f64) -> f64 {
        let stand = self.stands(walk.logs(), walk.last(), vix);
        rest.movement(&stand, self.close())
    }

    pub fn priced_and_expected(
        &self,
        rest: &SizeFormula,
        then: &Then,
        at: usize,
    ) -> Option<(f64, f64)> {
        let last = self.walk(then).last();
        let priced = then.priced(at).filter(|_| at < last)?;
        Some((priced, rest.movement(&self.stand_of(then.walk, at)?, last)))
    }

    pub fn named(&self, date: Date) -> Option<(&Walk, Option<&Walk>)> {
        let days = self.walks.days();
        let at = days.binary_search_by_key(&date, |walk| walk.date).ok()?;
        Some((&days[at], self.walks.day_before(at)))
    }

    pub fn by_their_own_clocks(
        &self,
        table: &PastTable,
        around: &judge::Known<'_>,
    ) -> Vec<Option<Then>> {
        let days: Vec<_> = table.days_before(self.day.date).collect();
        let of = |then: &Then| {
            let (day, walk) = (&days[then.walk], self.walk(then));
            let ahead = around.trading.through(day.date(), day.expiry())?;
            let clock = Clock::for_day(around.past, ahead, around.index, around.sessions).ok()?;
            let hours = Hours::of(around.sessions, around.index, day.date())?;
            Some(Then::of(
                day,
                (then.walk, walk.last()),
                (&clock, hours.open),
            ))
        };
        self.alike().iter().map(of).collect()
    }

    pub fn between(&self, from: usize, to: usize) -> f64 {
        let second = |at: usize| self.timed.hours.open + at as u64 * MINUTE;
        self.timed.clock.between(second(from), second(to))
    }

    pub fn moment(&self, minutes: &Minutes, second: u64) -> Option<Moment> {
        self.timed.moment(minutes, second)
    }
}
