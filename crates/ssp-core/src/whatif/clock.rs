use crate::clock::unix_second;
use crate::sim::settle::ProxyKind;
use crate::tables::SessionRow;
use crate::whatif::days::Index;
use crate::whatif::memory::{Memories, Squares, YearsMemory};
use crate::whatif::spot::{Hours, Minutes, holds_an_auction};
use time::macros::time;
use time::{Date, Weekday};

pub const SLOT: u64 = 300;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeastDays {
    pub usual: usize,
    pub scored: usize,
    pub auctions: usize,
    pub nights: usize,
}

impl LeastDays {
    pub const PLAN: Self = Self {
        usual: 200,
        scored: 250,
        auctions: 10,
        nights: 10,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NightKind {
    Ordinary,
    Weekend,
    Holiday,
}

impl NightKind {
    pub const ALL: [Self; 3] = [Self::Ordinary, Self::Weekend, Self::Holiday];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Weekend => "weekend",
            Self::Holiday => "holiday",
        }
    }

    pub fn between(date: Date, next: Date) -> Self {
        let mut skipped = std::iter::successors(date.next_day(), |day| day.next_day())
            .take_while(|day| *day < next)
            .peekable();
        if skipped.peek().is_none() {
            return Self::Ordinary;
        }
        let weekend = |day: Date| matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday);
        match skipped.all(weekend) {
            true => Self::Weekend,
            false => Self::Holiday,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PastDay {
    pub date: Date,
    pub vix: f64,
    pub night: Option<(NightKind, f64)>,
    pub slots: Vec<Option<f64>>,
    pub auction: Option<f64>,
}

impl PastDay {
    pub fn of(
        date: Date,
        hours: Hours,
        minutes: &Minutes,
        vix: f64,
        evening: Option<(Date, f64)>,
    ) -> Self {
        let move_to = |from: Option<f64>, to: Option<f64>| Some((to? / from?).ln());
        let opened = minutes.opened(hours.open);
        let slots = (hours.open..hours.close)
            .step_by(SLOT as usize)
            .map(|from| {
                let start = match from == hours.open {
                    true => opened,
                    false => minutes.at(from),
                };
                move_to(start, minutes.at(from + SLOT))
            })
            .collect();
        let night = evening.and_then(|(before, close)| {
            let gap = move_to(Some(close), opened)?;
            Some((NightKind::between(before, date), gap))
        });
        let ends = hours.auction_ends(date);
        Self {
            date,
            vix,
            night,
            slots,
            auction: ends.and_then(|ends| move_to(minutes.at(hours.close), minutes.at(ends))),
        }
    }

    fn squares(&self) -> Squares {
        let slots = self.slots.iter();
        slots
            .map(|slot| Some(squared((*slot)?, self.vix)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Sum {
    total: f64,
    days: u32,
}

impl Sum {
    fn add(&mut self, value: f64) {
        self.total += value;
        self.days += 1;
    }

    fn mean(self) -> Option<f64> {
        (self.days > 0).then(|| self.total / f64::from(self.days))
    }
}

fn squared(movement: f64, vix: f64) -> f64 {
    (movement / (vix / PERCENT)).powi(2)
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Sums {
    slots: Vec<Sum>,
    auction: Sum,
    nights: [Sum; NightKind::ALL.len()],
}

impl Sums {
    fn add(&mut self, day: &PastDay) {
        if self.slots.len() < day.slots.len() {
            self.slots.resize(day.slots.len(), Sum::default());
        }
        for (sum, square) in self.slots.iter_mut().zip(day.squares()) {
            if let Some(square) = square {
                sum.add(square);
            }
        }
        if let Some(movement) = day.auction {
            self.auction.add(squared(movement, day.vix));
        }
        if let Some((kind, gap)) = day.night {
            self.nights[kind as usize].add(squared(gap, day.vix));
        }
    }

    fn slots(&self) -> Squares {
        self.slots.iter().map(|sum| sum.mean()).collect()
    }

    fn night(&self, kind: NightKind, least: LeastDays) -> Result<f64, NoClock> {
        let known = self.nights[kind as usize];
        let enough = known.days as usize >= least.nights;
        known.mean().filter(|_| enough).ok_or(NoClock::FewNights)
    }

    fn auction(&self, least: LeastDays) -> Result<f64, NoClock> {
        let known = self.auction.mean();
        known
            .filter(|_| self.auction.days as usize >= least.auctions)
            .ok_or(NoClock::FewAuctions)
    }

    fn day(&self, stretches: &[Stretch], least: LeastDays) -> Result<f64, NoClock> {
        let within: f64 = stretches.iter().map(|stretch| stretch.weight).sum();
        Ok(within + self.night(NightKind::Ordinary, least)?)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Past {
    least: LeastDays,
    dates: Vec<Date>,
    sums: Vec<Sums>,
    memories: Memories,
}

impl Past {
    pub fn new(mut days: Vec<PastDay>, least: LeastDays) -> Self {
        days.sort_by_key(|day| day.date);
        let mut sums = vec![Sums::default()];
        for day in &days {
            let mut with = sums.last().cloned().unwrap_or_default();
            with.add(day);
            sums.push(with);
        }
        let squares = days.iter().map(|day| (day.date, day.squares()));
        Self {
            least,
            dates: days.iter().map(|day| day.date).collect(),
            sums,
            memories: Memories::of(squares.collect(), least),
        }
    }

    pub fn memories(&self) -> Vec<YearsMemory> {
        self.memories.each_year()
    }

    pub fn days_before(&self, date: Date) -> usize {
        self.dates.partition_point(|held| *held < date)
    }

    pub fn knows(&self, date: Date) -> Result<(), NoClock> {
        let sums = self.before(date)?;
        match holds_an_auction(date) {
            true => sums.auction(self.least).map(|_| ()),
            false => Ok(()),
        }
    }

    fn before(&self, date: Date) -> Result<&Sums, NoClock> {
        let days = self.days_before(date);
        match days < self.least.usual {
            true => Err(NoClock::FewDays),
            false => Ok(&self.sums[days]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
pub enum NoClock {
    #[error("too few free days stand before it")]
    FewDays,
    #[error("too few closing auctions stand before it")]
    FewAuctions,
    #[error("no index session is in force on one of its days")]
    NoHours,
    #[error("too few nights of a kind on its way stand before it")]
    FewNights,
    #[error("a five-minute slot of its day traded on no earlier day")]
    NoSlot,
}

impl NoClock {
    pub fn name(self) -> &'static str {
        match self {
            Self::FewDays => "few_past_days",
            Self::FewAuctions => "no_auction_weight",
            Self::NoHours => "no_index_hours",
            Self::FewNights => "no_night_weight",
            Self::NoSlot => "no_past_slot",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Stretch {
    from: u64,
    to: u64,
    weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clock {
    stretches: Vec<Stretch>,
    window: Option<(u64, u64)>,
    settles: u64,
}

impl Clock {
    pub fn for_day(
        past: &Past,
        days: &[Date],
        index: Index,
        sessions: &[SessionRow],
    ) -> Result<Self, NoClock> {
        let (Some(first), Some(expiry)) = (days.first(), days.last()) else {
            return Err(NoClock::NoHours);
        };
        let sums = past.before(*first)?;
        let before = past.days_before(*first);
        let slots = past.memories.reshaped(before, first.year(), sums.slots());
        let hours = days
            .iter()
            .map(|date| Hours::of(sessions, index, *date).ok_or(NoClock::NoHours))
            .collect::<Result<Vec<Hours>, NoClock>>()?;
        let mut stretches: Vec<Stretch> = Vec::new();
        let mut usual = 0.0;
        for (at, held) in hours.iter().enumerate() {
            if let Some(evening) = stretches.last().filter(|_| at > 0) {
                stretches.push(Stretch {
                    from: evening.to,
                    to: held.open,
                    weight: sums.night(NightKind::between(days[at - 1], days[at]), past.least)?,
                });
            }
            for (slot, from) in (held.open..held.close).step_by(SLOT as usize).enumerate() {
                stretches.push(Stretch {
                    from,
                    to: from + SLOT,
                    weight: slots.get(slot).copied().flatten().ok_or(NoClock::NoSlot)?,
                });
            }
            if let Some(ends) = held.auction_ends(days[at]) {
                stretches.push(Stretch {
                    from: held.close,
                    to: ends,
                    weight: sums.auction(past.least)?,
                });
            }
            if at == 0 {
                usual = sums.day(&stretches, past.least)?;
            }
        }
        for stretch in &mut stretches {
            stretch.weight /= usual;
        }
        let window = averaged_window(*expiry);
        let close = stretches.last().ok_or(NoClock::NoHours)?.to;
        Ok(Self {
            stretches,
            window,
            settles: window.map_or(close, |(_, to)| to.min(close)),
        })
    }

    pub fn settles(&self) -> u64 {
        self.settles
    }

    pub fn window(&self) -> Option<(u64, u64)> {
        self.window
    }

    pub fn left(&self, second: u64) -> f64 {
        self.weighed(second, self.settles, |from, to| {
            self.averaged(second, from, to)
        })
    }

    pub fn between(&self, from: u64, to: u64) -> f64 {
        self.weighed(from, to, |_, _| 1.0)
    }

    fn averaged(&self, second: u64, from: u64, to: u64) -> f64 {
        let within = |window: &(u64, u64)| from >= window.0 && to <= window.1;
        let Some((opens, ends)) = self.window.filter(within) else {
            return 1.0;
        };
        let to_come = |at: u64| (ends - at) as f64;
        let whole = to_come(second.max(opens));
        let still = to_come(from).powi(3) - to_come(to).powi(3);
        still / (3.0 * whole.powi(2) * (to - from) as f64)
    }

    fn weighed(&self, from: u64, to: u64, share: impl Fn(u64, u64) -> f64) -> f64 {
        self.stretches
            .iter()
            .filter(|stretch| stretch.from < to && stretch.to > from)
            .map(|stretch| {
                let (begins, ends) = (stretch.from.max(from), stretch.to.min(to));
                let held = (ends - begins) as f64 / (stretch.to - stretch.from) as f64;
                stretch.weight * held * share(begins, ends)
            })
            .sum()
    }
}

pub fn averaged_window(expiry: Date) -> Option<(u64, u64)> {
    (ProxyKind::on(expiry) == ProxyKind::Mean30Minutes).then(|| {
        (
            unix_second(expiry, time!(15:00)),
            unix_second(expiry, time!(15:30)),
        )
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/clock.rs"]
pub(crate) mod tests;
