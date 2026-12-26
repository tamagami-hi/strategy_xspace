use crate::whatif::alike::SEVERAL_LEFT;
use crate::whatif::along::Told;
use crate::whatif::average::Moment;
use crate::whatif::clock::{Clock, averaged_window};
use crate::whatif::cut::Cut;
use crate::whatif::days::Day;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{BEND, Read, Small, Stood, TILT};
use crate::whatif::form::{Group, Way};
use crate::whatif::growth::{Growth, gone};
use crate::whatif::judge;
use crate::whatif::judge::Timed;
use crate::whatif::known::{NotKnown, SmallSoFar};
use crate::whatif::past::MARK_EVERY;
use crate::whatif::past_table::{DayThen, PastTable};
use crate::whatif::size::{Lately, SizeFormula, Stand};
use crate::whatif::spot::{Hours, MINUTE};
use crate::whatif::walk::{Walk, Walks};
use time::Date;

const EVERY: usize = MARK_EVERY as usize;
const PERCENT: f64 = 100.0;
const STOOD_STILL: &str = "index_stood_still";
const NO_CLOCK: &str = "no_clock";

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

#[derive(Debug, Clone, PartialEq)]
pub struct Then {
    walk: usize,
    left: Vec<f64>,
    heights: Vec<f64>,
    tilts: Vec<f64>,
    small: Vec<Read>,
    unread_from: usize,
}

fn minutes_left(clock: &Clock, open: u64, last: usize) -> Vec<f64> {
    let second = |at: usize| open + at as u64 * MINUTE;
    (0..=last).map(|at| clock.left(second(at))).collect()
}

fn unread_from(expiry: Date, days_left: usize, open: u64) -> usize {
    let window = averaged_window(expiry).filter(|_| days_left == 0);
    window.map_or(usize::MAX, |(opens, _)| ((opens - open) / MINUTE) as usize)
}

fn less_usual(
    marks: &[Read],
    (left, unread_from): (&[f64], usize),
    growth: Option<&Growth>,
) -> Vec<Read> {
    let marks = marks.iter().zip(left.iter().step_by(EVERY)).enumerate();
    let marks = marks.map(|(mark, ([gap, tilt, bend], left))| {
        let usual = growth.map_or(0.0, |growth| growth.one_move_away(gone(*left)) - 1.0);
        match mark * EVERY <= unread_from {
            true => [*gap, *tilt, bend.map(|bend| bend - usual)],
            false => [*gap, None, None],
        }
    });
    marks.collect()
}

impl Then {
    fn of(day: &DayThen<'_>, walk: usize, (clock, open): (&Clock, u64)) -> Self {
        let minutes = day.minutes();
        let left = minutes_left(clock, open, minutes.len() - 1);
        let marks = minutes
            .clone()
            .step_by(EVERY)
            .zip(left.iter().step_by(EVERY));
        let marks = marks.map(|(minute, left)| match day.smile(minute) {
            Some(smile) if *left > 0.0 && smile.height_left > 0.0 => {
                ((smile.height_left / left.sqrt()).ln(), smile.tilt)
            }
            _ => (f64::NAN, f64::NAN),
        });
        let (heights, tilts) = marks.unzip();
        let small = minutes.step_by(EVERY).map(|minute| {
            let smile = day.smile(minute);
            [
                day.gap(minute),
                smile.map(|smile| smile.tilt),
                smile.and_then(|smile| smile.bend),
            ]
        });
        Self {
            walk,
            left,
            heights,
            tilts,
            small: small.collect(),
            unread_from: unread_from(day.expiry(), usize::from(day.days_left()), open),
        }
    }

    fn read(&self, at: usize) -> Option<(f64, f64)> {
        let (below, beyond) = (at / EVERY, at % EVERY);
        let share = beyond as f64 / EVERY as f64;
        let line = |marks: &[f64]| {
            let low = *marks.get(below)?;
            match beyond {
                0 => Some(low),
                _ => Some(low + share * (marks.get(below + 1)? - low)),
            }
        };
        let (height, tilt) = (line(&self.heights)?, line(&self.tilts)?);
        (height.is_finite() && tilt.is_finite()).then_some((height, tilt))
    }

    fn own(
        &self,
        logs: &[f64],
        run: Run,
        told: impl Fn(usize, Way, (f64, f64)) -> Option<Told>,
    ) -> Option<Vec<f32>> {
        let mut own = Vec::with_capacity(run.to - run.from);
        let (mut since, mut last) = (run.from, 0.0);
        let read_to = run.to.min(self.unread_from).max(run.from);
        if read_to > run.from {
            let (then, tilt) = self.read(run.from)?;
            let next = (run.from / EVERY + 1) * EVERY;
            for mark in (next..read_to).step_by(EVERY).chain([read_to]) {
                let (now, _) = self.read(mark)?;
                let movement = logs[mark] - logs[run.from];
                let times = (self.left[run.from], self.left[mark]);
                let told = told(mark, Way::of(0.0, movement), times)?;
                let part = now - told.height(then.exp(), tilt, movement).ln();
                let steps = (mark - since) as f64;
                own.extend((1..=mark - since).map(|step| {
                    let share = step as f64 / steps;
                    (last + share * (part - last)).exp() as f32
                }));
                (since, last) = (mark, part);
            }
        }
        own.resize(run.to - run.from, last.exp() as f32);
        own.iter().all(|own| own.is_finite()).then_some(own)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    pub run: usize,
    pub remembers: bool,
    pub one_size: bool,
}

#[derive(Debug)]
pub struct Behind {
    pub form: Form,
    pub left_out: Vec<(Date, &'static str)>,
    day: Day,
    timed: Timed,
    walks: Walks,
    alike: Vec<Then>,
    formula: SizeFormula,
    lately: Option<Lately>,
    left: Vec<f64>,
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
        let hours_of = |date: Date| Hours::of(around.sessions, around.index, date);
        let last = |hours: Hours| ((hours.close - hours.open) / MINUTE) as usize;
        let last_minute = |date: Date| hours_of(date).map(last);
        let walks = Walks::of(table, day.date, around.trading, last_minute);
        let left_of = |days_left: usize| days_left.min(SEVERAL_LEFT);
        let (mut alike, mut left_out) = (Vec::new(), Vec::new());
        for (place, then) in table.days_before(day.date).enumerate() {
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
                |days: &[Date]| Clock::with_numbers_of(day.date, around.past, days, known).ok();
            match days.and_then(clock).zip(hours_of(then.date())) {
                Some((clock, hours)) => alike.push(Then::of(&then, place, (&clock, hours.open))),
                None => left_out.push((then.date(), NO_CLOCK)),
            }
        }
        let evening = around.trading.before(day.date);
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
        let lately = week.and_then(|week| formula.usual().lately(week));
        Ok(Self {
            form,
            left_out,
            day,
            timed: timed.clone(),
            alike,
            formula,
            lately,
            left: minutes_left(&timed.clock, timed.hours.open, close),
            walks,
        })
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
        let group = self.group(run.from);
        let of = |at: usize| {
            let minutes = (at - run.from) as f64;
            let times = (self.left[run.from], self.left[at]);
            let [fall, rise] =
                Way::ALL.map(|way| Told::after(minutes, dialled, (group, way), vix, times));
            Some([fall?, rise?])
        };
        (run.from + 1..=run.to).map(of).collect()
    }

    pub fn size(&self, logs: &[f64], at: usize, vix: f64) -> f64 {
        self.formula.size(&Stand {
            logs,
            at,
            vix,
            lately: self.lately,
        })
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
        let week = self.walks.week_before(then.walk);
        let lately = week.and_then(|week| self.formula.usual().lately(week));
        if self.knows_lately() && lately.is_none() {
            return None;
        }
        let size = self.formula.size(&Stand {
            logs: walk.logs(),
            at: sized_at,
            vix: walk.vix(sized_at)?,
            lately,
        });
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
            own: then.own(walk.logs(), run, told)?,
        })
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
        let marks = less_usual(&so_far.marks, (&self.left, unread), growth);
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
