use super::*;
use crate::archive::chain::day::DayColumns;
use crate::candles::chain::ChainFrame;
use crate::whatif::held::tests::{rows, what_if};
use crate::whatif::made::{Held, Market, Truth};
use crate::whatif::played::Closes;
use crate::whatif::played::tests::{
    DATE, Frames, Written, by_the_second, open_of, seconds_day, turned_round,
};
use std::cell::Cell;
use time::macros::date;

const EXPIRY: Date = date!(2021 - 01 - 07);
const EVENING: Evening = Evening {
    index: 14_010.5,
    vix: 13.7,
};

fn the_day(date: Date) -> Day {
    Day {
        date,
        expiry: EXPIRY,
        days_left: usize::from(date < EXPIRY),
    }
}

pub(crate) fn known_on(day: &impl PlayedDay, second: u64) -> Result<Known, NotKnown> {
    let rows = rows();
    let held = rows.held(&what_if(), crate::whatif::days::Index::Nifty);
    let of = the_day(day.date());
    let timed = Timed::of(of, &held.known()).unwrap();
    let before = Before {
        day: of,
        timed: &timed,
        evening: EVENING,
    };
    Known::at(day, second, before)
}

fn at(date: Date, minute: u64) -> u64 {
    open_of(date) + minute * MINUTE
}

struct Watched<'a, D> {
    day: &'a D,
    until: u64,
    latest: Cell<u64>,
}

impl<D: PlayedDay> Watched<'_, D> {
    fn asked(&self, ends: u64) {
        assert!(ends <= self.until, "{ends} is after {}", self.until);
        self.latest.set(self.latest.get().max(ends));
    }
}

impl<D: PlayedDay> PlayedDay for Watched<'_, D> {
    fn date(&self) -> Date {
        self.day.date()
    }

    fn expiry(&self) -> Option<Date> {
        self.day.expiry()
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.asked(open);
        self.day.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        self.asked(ends);
        self.day.closes(ends)
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        self.asked(ends);
        self.day.traded(open, ends)
    }
}

#[test]
fn a_day_whose_later_minutes_are_others_or_missing_gives_the_same_start() {
    for (date, minutes) in [(DATE, [1, 30, 200, 374]), (EXPIRY, [16, 100, 181, 240])] {
        let whole = Written::candles(date).read();
        for minute in minutes {
            let second = at(date, minute);
            let known = known_on(&whole, second).unwrap();
            assert_eq!(known.index().last().unwrap().0, second);
            let missing = Written::candles(date).after(second, |_| Vec::new());
            let missing = missing.read();
            assert_eq!(missing.len() as u64, minute);
            assert_eq!(known_on(&missing, second), Ok(known.clone()));
            let others = Written::candles(date).after(second, turned_round).read();
            let differs = |day: &dyn PlayedDay| day.closes(at(date, 375));
            assert!(minute == 374 || differs(&others) != differs(&whole));
            assert_eq!(known_on(&others, second), Ok(known));
        }
    }
}

fn changed(frames: &Frames, from: u64) -> Frames {
    let mut changed = frames.clone();
    let later = changed.iter_mut().filter(|(second, ..)| *second >= from);
    for (_, (index, vix), rows) in later {
        (*index, *vix) = (*index + 12_345, *vix * 2);
        for (_, call, put) in rows {
            for quote in [call, put] {
                quote.ltp += 900;
                quote.volume += 7_500;
            }
        }
    }
    changed
}

#[test]
fn a_day_by_the_second_is_the_day_of_candles_and_its_later_seconds_change_nothing() {
    let candles = Written::candles(DATE).read();
    let frames = by_the_second(&candles);
    let read = |frames: &Frames| seconds_day(DATE, EXPIRY, frames);
    let (_whole, whole) = read(&frames);
    for minute in [1, 30, 200] {
        let second = at(DATE, minute);
        let known = known_on(&candles, second).unwrap();
        let of = |day: &DayColumns| known_on(day, second).unwrap();
        assert_eq!(of(&whole), known);
        let (_others, others) = read(&changed(&frames, second));
        assert_eq!(of(&others), known);
        let mut missing = frames.clone();
        missing.retain(|(of, ..)| *of < second);
        let (_missing, missing) = read(&missing);
        assert_eq!(of(&missing), known);
        let (_earlier, earlier) = read(&changed(&frames, second - 1));
        assert!(of(&earlier) != known, "the minute's own last second counts");
    }
}

#[test]
fn no_later_minute_is_ever_asked_for() {
    let candles = Written::candles(EXPIRY).read();
    let (_root, seconds) = seconds_day(EXPIRY, EXPIRY, &by_the_second(&candles));
    for minute in [1, 47, 240] {
        let until = at(EXPIRY, minute);
        let watched = |until| Watched {
            day: &seconds,
            until,
            latest: Cell::new(0),
        };
        let day = watched(until);
        assert!(known_on(&day, until).is_ok());
        assert_eq!(day.latest.get(), until);
    }
}

#[test]
fn a_start_holds_what_stood_at_its_minute() {
    let day = Written::candles(DATE).read();
    let known = known_on(&day, at(DATE, 100)).unwrap();
    assert_eq!((known.date(), known.minute()), (DATE, 9 * 60 + 15 + 100));
    assert_eq!((known.day(), known.evening()), (the_day(DATE), EVENING));
    assert_eq!(known.hours().open, at(DATE, 0));
    let closes = |minutes: &Minutes| minutes.within(0, u64::MAX).count();
    assert_eq!((closes(known.index()), closes(known.vix())), (100, 100));
    assert!(known.index().opened(at(DATE, 0)).is_some());
    assert_eq!(
        known.moment().index,
        known.index().at(known.second()).unwrap()
    );
    let cut = cut(known.prices(), known.moment()).unwrap();
    assert_eq!(known.cut(), &cut);
    let gap = (cut.forward / known.moment().index).ln();
    assert_eq!(known.gap(), Some(gap));
}

struct InHand<'a> {
    day: Day,
    frames: &'a [ChainFrame],
}

impl InHand<'_> {
    fn at(&self, ends: u64) -> Option<&ChainFrame> {
        let closes = |frame: &&ChainFrame| frame.timestamp_ms / 1_000 + MINUTE == ends;
        self.frames.iter().find(closes)
    }
}

impl PlayedDay for InHand<'_> {
    fn date(&self) -> Date {
        self.day.date
    }

    fn expiry(&self) -> Option<Date> {
        Some(self.day.expiry)
    }

    fn opened(&self, _: u64) -> Option<f64> {
        None
    }

    fn closes(&self, ends: u64) -> Closes {
        let of = |cell: fn(&ChainFrame) -> Option<i64>| Some(cell(self.at(ends)?)? as f64 / 100.0);
        Closes {
            index: of(|frame| frame.spot.close()),
            vix: of(|frame| frame.vix.close()),
        }
    }

    fn traded(&self, _: u64, ends: u64) -> Option<Prices> {
        self.at(ends).map(Prices::traded)
    }
}

#[test]
fn a_start_inside_the_settlement_s_average_knows_its_mean_so_far() {
    let dates = crate::whatif::made::weekdays(date!(2023 - 06 - 05), 4);
    let held = Held::of(Market {
        height: 0.02,
        ..Market::of(Truth::Moves, dates)
    });
    let day = held.market.days()[1];
    let frames = held.market.frames(&day);
    let timed = Timed::of(day, &held.known()).unwrap();
    let known = |minute| {
        let before = Before {
            day,
            timed: &timed,
            evening: EVENING,
        };
        let day = InHand {
            day,
            frames: &frames,
        };
        Known::at(&day, at(day.day.date, minute), before).unwrap()
    };
    let (before, within) = (known(345), known(355));
    assert_eq!(before.moment().settling, Settling::Whole);
    assert!(before.gap().is_some());
    let minutes = within.index().within(before.second(), within.second());
    let closes: Vec<f64> = minutes.map(|(_, close)| close).collect();
    assert_eq!(closes.len(), 10);
    let mean = closes.iter().sum::<f64>() / 10.0;
    let left = 20.0 / 30.0;
    assert_eq!(within.moment().settling, Settling::Part { left, mean });
    assert_eq!(within.gap(), None);
}

#[test]
fn india_vix_is_the_evening_s_until_half_past_nine() {
    let day = Written::candles(DATE).read();
    let vix = |minute| {
        let known = known_on(&day, at(DATE, minute)).unwrap();
        assert_eq!(known.vix_is_steady(), minute >= 15);
        known.india_vix()
    };
    let of_the_day = day.closes(at(DATE, 15)).vix;
    assert!(of_the_day.is_some_and(|vix| vix != EVENING.vix));
    assert_eq!([vix(1), vix(14)], [Some(EVENING.vix); 2]);
    assert_eq!([vix(15), vix(200)], [of_the_day; 2]);
}

struct Without<'a, D> {
    day: &'a D,
    index: Option<f64>,
    vix: bool,
    chain: Option<Prices>,
}

impl<D: PlayedDay> PlayedDay for Without<'_, D> {
    fn date(&self) -> Date {
        self.day.date()
    }

    fn expiry(&self) -> Option<Date> {
        self.day.expiry()
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.day.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        let held = self.day.closes(ends);
        Closes {
            index: held
                .index
                .zip(self.index)
                .map(|(index, times)| times * index),
            vix: held.vix.filter(|_| self.vix),
        }
    }

    fn traded(&self, _: u64, _: u64) -> Option<Prices> {
        self.chain.clone()
    }
}

#[test]
fn a_minute_that_cannot_be_started_from_is_refused_by_its_reason() {
    let day = Written::candles(DATE).read();
    let open = at(DATE, 0);
    let refused = |second: u64| known_on(&day, second).unwrap_err();
    for second in [open - MINUTE, open, open + 90, at(DATE, 375), at(DATE, 400)] {
        assert_eq!(refused(second), NotKnown::NoMinute, "{second}");
    }
    let ten = at(DATE, 45);
    let chain = day.traded(open, ten).unwrap();
    let without = |index, vix, chain: Option<&Prices>| {
        let day = Without {
            day: &day,
            index,
            vix,
            chain: chain.cloned(),
        };
        known_on(&day, ten).unwrap_err().name()
    };
    assert_eq!(without(None, true, Some(&chain)), "no_index");
    assert_eq!(without(Some(1.0), false, Some(&chain)), "no_vix");
    assert_eq!(without(Some(1.0), true, None), "no_chain");
    let mut few = chain.clone();
    few.puts.fill(None);
    assert_eq!(without(Some(1.0), true, Some(&few)), "no_smile");
    for (times, far) in [(0.96, true), (0.98, false), (1.02, false), (1.04, true)] {
        let held = Without {
            day: &day,
            index: Some(times),
            vix: true,
            chain: Some(chain.clone()),
        };
        let reason = NotKnown::NoSmile("forward_far_from_the_index");
        assert_eq!(known_on(&held, ten).err(), far.then_some(reason), "{times}");
    }
    let held = rows();
    let held = held.held(&what_if(), crate::whatif::days::Index::Nifty);
    let timed = Timed::of(the_day(DATE), &held.known()).unwrap();
    let another = Before {
        day: the_day(EXPIRY),
        timed: &timed,
        evening: EVENING,
    };
    assert_eq!(Known::at(&day, ten, another), Err(NotKnown::AnotherDay));
}
