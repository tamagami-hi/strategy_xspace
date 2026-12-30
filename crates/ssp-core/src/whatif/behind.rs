use crate::whatif::alike::SEVERAL_LEFT;
use crate::whatif::along::Told;
use crate::whatif::average::Moment;
use crate::whatif::clock::{Clock, averaged_window};
use crate::whatif::cut::Cut;
use crate::whatif::days::Day;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{BEND, Read, Small, Stood, TILT};
use crate::whatif::form::{Group, Way};
use crate::whatif::growth::Growth;
use crate::whatif::judge;
use crate::whatif::judge::Timed;
use crate::whatif::known::{NotKnown, SmallSoFar};
use crate::whatif::last_half::LastHalf;
use crate::whatif::past_table::PastTable;
use crate::whatif::size::{Lately, SizeFormula};
use crate::whatif::spot::{Hours, MINUTE};
use crate::whatif::then::{Then, minutes_left};
use crate::whatif::unread::{less_usual, unread_from};
use crate::whatif::walk::{Walk, Walks};
use morning::Mornings;
use time::Date;

mod beside;
pub(super) mod morning;
mod tomorrow;

const PERCENT: f64 = 100.0;
const STOOD_STILL: &str = "index_stood_still";
const NO_CLOCK: &str = "no_clock";
const NO_CLOCK_OF_ITS_OWN: &str = "no_clock_of_its_own";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub from: usize,
    pub to: usize,
}

pub fn runs(from: usize, close: usize, length: usize) -> Vec<Run> {
    let cuts = (length..close).step_by(length).filter(|cut| *cut > from);
    let ends = cuts.chain([close]);
    let mut from = from;
    ends.map(|to| Run {
        from: std::mem::replace(&mut from, to),
        to,
    })
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    pub run: usize,
    pub remembers: bool,
    pub one_size: bool,
    pub every_day: bool,
    pub like: bool,
    pub whole: bool,
    pub like_smile: bool,
    pub own_clock: bool,
    pub like_morning: bool,
}

impl Form {
    pub const fn plain(run: usize) -> Self {
        Self {
            run,
            remembers: false,
            one_size: false,
            every_day: false,
            like: false,
            whole: false,
            like_smile: false,
            own_clock: false,
            like_morning: false,
        }
    }
}

#[derive(Debug)]
pub struct Behind {
    pub(super) as_of: Date,
    pub form: Form,
    pub left_out: Vec<(Date, &'static str)>,
    day: Day,
    timed: Timed,
    walks: Walks,
    alike: Vec<Then>,
    by_their_clocks: Option<Vec<Option<Then>>>,
    pub(super) every: Vec<Then>,
    formula: SizeFormula,
    lately: Option<Lately>,
    week: Vec<f64>,
    left: Vec<f64>,
    pub(super) last_half: Option<LastHalf>,
    mornings: Option<Mornings>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lent {
    pub walk: usize,
    pub size: f64,
    pub moved: f64,
    pub vix: f64,
    pub own: Vec<f32>,
}

impl Behind {
    pub fn of(
        (day, timed): (Day, &Timed),
        table: &PastTable,
        around: &judge::Known<'_>,
        recent: &[Walk],
        form: Form,
    ) -> Result<Self, NotKnown> {
        Self::as_known_on(day.date, (day, timed), (table, around), recent, form)
    }

    pub fn as_known_on(
        as_of: Date,
        (day, timed): (Day, &Timed),
        (table, around): (&PastTable, &judge::Known<'_>),
        recent: &[Walk],
        form: Form,
    ) -> Result<Self, NotKnown> {
        let hours_of = |date: Date| Hours::of(around.sessions, around.index, date);
        let last = |hours: Hours| ((hours.close - hours.open) / MINUTE) as usize;
        let last_minute = |date: Date| hours_of(date).map(last);
        let walks = Walks::of(table, as_of, around.trading, last_minute);
        let left_of = |days_left: usize| days_left.min(SEVERAL_LEFT);
        let (mut alike, mut every, mut left_out) = (Vec::new(), Vec::new(), Vec::new());
        for (place, then) in table.days_before(as_of).enumerate() {
            if form.every_day && !walks.days()[place].stood_still() {
                every.push(Then::unread(place));
            }
            if left_of(usize::from(then.days_left())) != left_of(day.days_left) {
                continue;
            }
            if walks.days()[place].stood_still() {
                left_out.push((then.date(), STOOD_STILL));
                continue;
            }
            let days = around.trading.through(then.date(), then.expiry());
            let known = (around.index, around.sessions);
            let clock =
                |days: &[Date]| Clock::with_numbers_of(as_of, around.past, days, known).ok();
            match days.and_then(clock).zip(hours_of(then.date())) {
                Some((clock, hours)) => {
                    let walk = (place, walks.days()[place].last());
                    alike.push(Then::of(&then, walk, (&clock, hours.open)));
                }
                None => left_out.push((then.date(), NO_CLOCK)),
            }
        }
        let evening = around.trading.before(as_of);
        let mut lately = Walks::default();
        recent
            .iter()
            .for_each(|walk| lately.add(walk.clone(), around.trading));
        let week = [&lately, &walks].into_iter().find_map(|walks| {
            let week = walks.last_week()?;
            (week.last().map(|walk| walk.date) == evening).then_some(week)
        });
        let close = last(timed.hours);
        let ahead = if form.remembers { form.run } else { close };
        let formula = SizeFormula::made(&walks, ahead, week.is_some());
        let formula = formula.ok_or(NotKnown::FewPastDays(walks.days().len()))?;
        let week = week.map_or_else(Vec::new, |week| formula.usual().sizes(week));
        let mut behind = Self {
            as_of,
            form,
            left_out,
            day,
            timed: timed.clone(),
            alike,
            by_their_clocks: None,
            every,
            formula,
            lately: Lately::of(&week),
            week,
            left: minutes_left(&timed.clock, timed.hours.open, close),
            mornings: (form.like_morning).then(|| Mornings::of(&walks, table.days_before(as_of))),
            walks,
            last_half: None,
        };
        let known = (around.index, table);
        behind.last_half = LastHalf::of(&behind, timed.hours.open, known);
        if form.own_clock {
            let own = behind.by_their_own_clocks(table, around);
            let without = behind.alike.iter().zip(&own);
            let without = without.filter(|(_, own)| own.is_none());
            let dates = without.map(|(then, _)| behind.walk(then).date);
            let named: Vec<_> = dates.map(|date| (date, NO_CLOCK_OF_ITS_OWN)).collect();
            behind.left_out.extend(named);
            behind.by_their_clocks = Some(own);
        }
        Ok(behind)
    }

    pub fn day(&self) -> Day {
        self.day
    }

    pub fn close(&self) -> usize {
        self.left.len() - 1
    }

    pub fn left(&self, at: usize) -> f64 {
        self.left[at]
    }

    pub fn alike(&self) -> &[Then] {
        &self.alike
    }

    pub fn walk(&self, then: &Then) -> &Walk {
        &self.walks.days()[then.walk]
    }

    pub fn knows_lately(&self) -> bool {
        self.lately.is_some()
    }

    pub fn group(&self, at: usize) -> Group {
        Group::of(
            &self.day,
            self.timed.clock.settles(),
            self.timed.hours.open + at as u64 * MINUTE,
        )
    }

    pub fn told(
        &self,
        run: Run,
        dialled: &dyn Dialled,
        vix: f64,
    ) -> Option<Vec<[Told; Way::ALL.len()]>> {
        let of = |at: usize| {
            let [fall, rise] = Way::ALL.map(|way| self.told_at((run.from, at), way, dialled, vix));
            Some([fall?, rise?])
        };
        (run.from + 1..=run.to).map(of).collect()
    }

    pub fn told_at(
        &self,
        (from, at): (usize, usize),
        way: Way,
        dialled: &dyn Dialled,
        vix: f64,
    ) -> Option<Told> {
        let times = (self.left[from], self.left[at]);
        let place = (self.group(from), way);
        Told::after((at - from) as f64, dialled, place, vix, times)
    }

    pub fn small_of(&self, so_far: &SmallSoFar, growth: Option<&Growth>) -> Vec<Read> {
        let (day, open) = (self.day, self.timed.hours.open);
        let unread = unread_from(day.expiry, day.days_left, open);
        less_usual(&so_far.marks, (&self.left, unread), growth)
    }

    pub fn size(&self, logs: &[f64], at: usize, vix: f64) -> f64 {
        self.formula.size(&self.stands(logs, at, vix))
    }

    fn moved(&self, walk: &Walk, (from, to): (usize, usize)) -> f64 {
        walk.squares(from, to).sqrt() / self.usual(1.0, (from, to))
    }

    pub fn of_the_rest(&self, then: &Then, from: usize) -> Option<f64> {
        let (walk, to) = (self.walk(then), self.close());
        let whole = walk.holds(from, to);
        whole.then(|| self.moved(walk, (from, to)))
    }

    pub fn usual(&self, vix: f64, (from, to): (usize, usize)) -> f64 {
        vix * self.formula.usual().between(from, to).sqrt()
    }

    pub fn walks(&self) -> &[Walk] {
        self.walks.days()
    }

    pub fn unit(&self, (logs, vix): (&[f64], f64), (at, to): (usize, usize)) -> f64 {
        self.size(logs, at, vix) * self.usual(1.0, (at, to))
    }

    pub fn unit_then(&self, walk: usize, (at, to): (usize, usize)) -> Option<f64> {
        let then = &self.walks.days()[walk];
        let whole = then.holds(at, to) && !then.stood_still();
        whole.then(|| Some(self.said(walk, at)? * self.usual(1.0, (at, to))))?
    }

    fn said(&self, walk: usize, at: usize) -> Option<f64> {
        Some(self.formula.size(&self.stand_of(walk, at)?))
    }

    pub(super) fn came_over_said(&self, walk: usize, (from, to): (usize, usize)) -> Option<f64> {
        let said = self.said(walk, from)?;
        let walk = &self.walks.days()[walk];
        let whole = walk.holds(from, to) && !walk.stood_still();
        whole.then(|| self.moved(walk, (from, to)) / said)
    }

    pub fn lent(
        &self,
        then: &Then,
        run: Run,
        sized_at: usize,
        dialled: &dyn Dialled,
    ) -> Option<Lent> {
        let walk = self.walk(then);
        if !walk.holds(run.from, run.to) {
            return None;
        }
        let size = self.said(then.walk, sized_at)?;
        let group = self.group(run.from);
        let (began, ended) = walk.vix(run.from).zip(walk.vix(run.to))?;
        let vix = PERCENT * walk.vix(0).or(walk.vix(sized_at))?;
        let told = |at: usize, way: Way, times: (f64, f64)| {
            Told::after((at - run.from) as f64, dialled, (group, way), vix, times)
        };
        Some(Lent {
            walk: then.walk,
            size,
            moved: self.moved(walk, (run.from, run.to)),
            vix: ended / began,
            own: self.by_its_clock(then)?.own(walk.logs(), run, told)?,
        })
    }

    fn by_its_clock<'a>(&'a self, then: &'a Then) -> Option<&'a Then> {
        let own = self.by_their_clocks.as_ref();
        let Some(own) = own.filter(|_| then.is_read()) else {
            return Some(then);
        };
        let at = self
            .alike
            .binary_search_by_key(&then.walk, |held| held.walk);
        own[at.ok()?].as_ref()
    }

    pub fn stood(&self, then: &Then, growth: Option<&Growth>) -> Stood {
        Stood::of(less_usual(
            &then.small,
            (&then.left, then.unread_from),
            growth,
        ))
    }

    pub fn stands_off(&self, so_far: &SmallSoFar, at: usize, growth: Option<&Growth>) -> Small {
        let (day, open) = (self.day, self.timed.hours.open);
        let unread = unread_from(day.expiry, day.days_left, open);
        let marks = self.small_of(so_far, growth);
        let mut now = less_usual(&[so_far.now], (&self.left[at..], unread), growth)[0];
        if at > unread {
            (now[TILT], now[BEND]) = (None, None);
        }
        Stood::of(marks).off_now(now)
    }

    pub fn averaged(&self) -> Option<(u64, u64)> {
        averaged_window(self.day.expiry).filter(|_| self.day.days_left == 0)
    }

    pub fn standing(&self, cut: &Cut, second: u64) -> Moment {
        self.timed.standing(cut, second)
    }

    pub fn standing_at(&self, cut: &Cut, index: f64, second: u64) -> Moment {
        self.timed.standing_at(cut, index, second)
    }

    pub fn settles(&self) -> u64 {
        self.timed.clock.settles()
    }

    pub fn years(&self, second: u64) -> f64 {
        self.timed.years(second)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/behind.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/behind_named.rs"]
pub(crate) mod named_tests;
