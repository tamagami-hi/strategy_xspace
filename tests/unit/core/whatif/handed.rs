use crate::archive::chain::columns::Side;
use crate::whatif::behind::Behind;
use crate::whatif::behind::tests::{MadeDay, Played, REMEMBERS, RULE, VIX, World};
use crate::whatif::cut::Prices;
use crate::whatif::days::Day as OneDay;
use crate::whatif::known::{Before, Evening, Known};
use crate::whatif::peak::{NoPeak, Peak, Peaks};
use crate::whatif::played::{Closes, PlayedDay};
use crate::whatif::price::Contract;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::spot::MINUTE;
use std::cell::Cell;
use time::Date;

pub(crate) const PUT: Contract = Contract {
    side: Side::Put,
    strike: 25_000.0,
};
pub(crate) const CALL: Contract = Contract {
    side: Side::Call,
    strike: 25_000.0,
};
pub(crate) const BEGAN: usize = 60;
pub(crate) const BOTTOM: usize = 90;
pub(crate) const LATER: usize = 130;

pub(crate) struct Handed {
    pub world: World,
    pub today: MadeDay,
    pub prices: Vec<(usize, Contract, Option<f64>)>,
    pub silent: Vec<usize>,
}

pub(crate) struct Day<'a> {
    played: Played<'a>,
    handed: &'a Handed,
    pub latest: Cell<u64>,
}

impl Day<'_> {
    fn minute(&self, second: u64) -> usize {
        ((second - self.played.timed.hours.open) / MINUTE) as usize
    }

    fn asked(&self, second: u64) {
        self.latest.set(self.latest.get().max(second));
    }
}

impl PlayedDay for Day<'_> {
    fn date(&self) -> Date {
        self.played.date()
    }

    fn expiry(&self) -> Option<Date> {
        self.played.expiry()
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.played.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        self.asked(ends);
        self.played.closes(ends)
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        self.asked(ends);
        let minute = self.minute(ends);
        let mut prices = self.played.traded(open, ends)?;
        for (at, of, price) in &self.handed.prices {
            let place = prices.strikes.iter().position(|held| *held == of.strike)?;
            if *at == minute {
                match of.side {
                    Side::Call => prices.calls[place] = *price,
                    Side::Put => prices.puts[place] = *price,
                }
            }
        }
        (!self.handed.silent.contains(&minute)).then_some(prices)
    }
}

pub(crate) fn fall(minute: usize) -> f64 {
    let gone = |from: usize| (minute - from) as f64;
    match minute {
        ..=60 => 25_000.0,
        61..=90 => 25_000.0 - 10.0 * gone(BEGAN),
        91..=120 => 24_700.0 + 5.0 * gone(BOTTOM),
        121..=200 => 24_850.0,
        201..=225 => 24_850.0 - 10.0 * gone(200),
        _ => 24_600.0,
    }
}

fn rise(minute: usize) -> f64 {
    50_000.0 - fall(minute)
}

pub(crate) fn heat(minute: usize) -> f64 {
    let along = |from: usize, minutes: f64| ((minute - from) as f64 / minutes).min(1.0);
    match minute {
        ..=60 => 0.0085,
        61..=90 => 0.0085 + 0.0020 * along(BEGAN, 30.0),
        _ => 0.0105 - 0.0010 * along(BOTTOM, 40.0),
    }
}

impl Handed {
    pub(crate) fn of(
        days_left: usize,
        index: impl Fn(usize) -> f64,
        height: impl Fn(usize) -> f64,
    ) -> Self {
        let Play { world, mut today } = play(days_left);
        today.logs = (0..=375).map(|minute| index(minute).ln()).collect();
        today.heights = (0..=375).map(height).collect();
        today.ahead = 1.0;
        Self {
            world,
            today,
            prices: Vec::new(),
            silent: Vec::new(),
        }
    }

    pub(crate) fn fell(days_left: usize) -> Self {
        Self::of(days_left, fall, heat)
    }

    pub(crate) fn rose() -> Self {
        Self::of(1, rise, heat)
    }

    pub(crate) fn with(
        mut self,
        minute: usize,
        of: Contract,
        price: impl Into<Option<f64>>,
    ) -> Self {
        self.prices.push((minute, of, price.into()));
        self
    }

    pub(crate) fn played<T>(
        &self,
        minute: usize,
        ask: impl Fn(&Day<'_>, &Known, &Behind) -> T,
    ) -> T {
        let timed = self.world.timed(self.today.day);
        let day = Day {
            played: Played {
                made: &self.today,
                timed: &timed,
            },
            handed: self,
            latest: Cell::new(0),
        };
        let known = known(&day, (&self.world, self.today.day), minute);
        let behind = self.world.behind(self.today.day, REMEMBERS);
        ask(&day, &known, &behind)
    }

    pub(crate) fn at<T>(&self, minute: usize, ask: impl Fn(&Peaks<'_>) -> T) -> T {
        self.played(minute, |day, known, behind| {
            ask(&Peaks::read(day, known, behind, &RULE))
        })
    }

    pub(crate) fn peak(&self, minute: usize, legs: &[Contract]) -> Result<Peak, NoPeak> {
        self.at(minute, |peaks| peaks.of(legs))
    }

    pub(crate) fn second(&self, minute: usize) -> u64 {
        self.world.timed(self.today.day).hours.open + minute as u64 * MINUTE
    }
}

pub(crate) fn known(day: &impl PlayedDay, (world, of): (&World, OneDay), minute: usize) -> Known {
    let timed = world.timed(of);
    let before = Before {
        day: of,
        timed: &timed,
        evening: Evening {
            index: 25_000.0,
            vix: VIX,
        },
    };
    Known::at(day, timed.hours.open + minute as u64 * MINUTE, before).unwrap()
}
