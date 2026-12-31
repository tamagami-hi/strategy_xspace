use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::calendar::{Calendar, CandleDate};
use crate::candles::replay_day::CandleReplayDay;
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use crate::whatif::answered::{Answer, Answered, Method};
use crate::whatif::clock::LeastDays;
use crate::whatif::cut::Prices;
use crate::whatif::days::Index;
use crate::whatif::held::Tables;
use crate::whatif::lock::Question;
use crate::whatif::looking::{Asks, LaterDay};
use crate::whatif::past_file::read_past;
use crate::whatif::played::Closes;
use crate::whatif::played::tests::{one_strike, open_of, seconds_day};
use crate::whatif::spot::tests::sessions;
use crate::whatif::whatif_days::{LATER, RUNNING, RUNNING_EXPIRY, ends};
use crate::whatif::whatif_world::{DAY, EXPIRY, World, dates_to, ends_on, holidays, levels, rule};
use time::macros::date;

const FORM: Form = Form {
    remembers: true,
    ..Form::plain(120)
};
const LTP: Column = Column::Price(PriceField::Ltp);

pub(crate) struct Held {
    pub(crate) world: World,
    pub(crate) ground: Ground,
    table: PastTable,
}

impl Held {
    fn new() -> Self {
        Self::of(World::new())
    }

    pub(crate) fn of(world: World) -> Self {
        let (sessions, holidays) = (sessions(), holidays());
        let rates = [crate::tables::RiskFreeRateRow {
            id: 1,
            effective_from: date!(2020 - 01 - 01),
            rate_ppb: 60_000_000,
        }];
        let tables = Tables {
            sessions: &sessions,
            rates: &rates,
            holidays: &holidays,
            admin_sha256: "ad",
        };
        let least = LeastDays::PLAN;
        let ground = Ground::read(&world.candles(), Index::Nifty, tables, least, 2).unwrap();
        let table = PastTable::of(&read_past(&world.table()).unwrap());
        Self {
            world,
            ground,
            table,
        }
    }

    fn start(&self, date: Date, expiry: Date) -> Result<Start, NoStart> {
        self.asked(Asks::ToStart(&Answered::default()), (date, expiry))
    }

    pub(crate) fn asked(&self, asks: Asks<'_>, day: (Date, Date)) -> Result<Start, NoStart> {
        let candles = self.world.candles();
        self.from(Folders::of_candles(&candles, asks), day)
    }

    fn from(&self, folders: Folders<'_>, day: (Date, Date)) -> Result<Start, NoStart> {
        Start::of((&self.ground, &self.table), folders, day, FORM)
    }
}

pub(crate) struct WithHoles<'a> {
    pub(crate) whole: &'a CandleReplayDay,
    pub(crate) missing: std::ops::Range<u64>,
}

impl PlayedDay for WithHoles<'_> {
    fn date(&self) -> Date {
        self.whole.date()
    }

    fn expiry(&self) -> Option<Date> {
        PlayedDay::expiry(self.whole)
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.whole.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        let closes = self.whole.closes(ends);
        let index = closes.index.filter(|_| !self.missing.contains(&ends));
        Closes { index, ..closes }
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        self.whole.traded(open, ends)
    }
}

pub(crate) fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

#[test]
fn a_day_starts_from_its_evening_its_week_and_the_days_before_it() {
    let held = Held::new();
    let start = held.start(DAY, EXPIRY).unwrap();
    assert_eq!((start.day.date, start.day.days_left), (DAY, 2));
    assert_eq!(start.hours().close, ends(360), "the index stops at 15:15");
    assert!(start.behind.knows_lately());
    let pivots = start.pivots.as_ref().unwrap();
    assert_eq!(pivots.session, date!(2026 - 08 - 27));
    assert!(start.behind.alike().len() > 100);
    let columns = [
        LTP,
        Column::Quantity(crate::archive::chain::columns::QuantityField::Volume),
    ];
    let minutes = CandleReplayDay::open_index(&held.world.candles(), nifty(), DAY, &[LTP]).unwrap();
    let seconds = DayColumns::open(&held.world.archive(), nifty(), DAY, &columns).unwrap();
    let known = start.known(&minutes, ends(31)).unwrap();
    assert_eq!(start.known(&seconds, ends(31)).unwrap(), known);
    let evening = levels(date!(2026 - 08 - 27))[375] as f64 / 100.0;
    assert_eq!(
        (known.evening().index, known.evening().vix),
        (evening, 14.0)
    );
    assert_eq!(
        start.known(&minutes, ends(360)).unwrap_err(),
        NotKnown::NoMinute
    );
    let without = |count: u64| WithHoles {
        whole: &minutes,
        missing: ends(20 - count)..ends(20),
    };
    assert!(start.known(&without(3), ends(31)).is_ok());
    let refused = start.known(&without(4), ends(31)).unwrap_err();
    assert_eq!(refused, NotKnown::MinutesMissing(4));
    assert_eq!(refused.name(), "minutes_missing");
    let before_the_last_hour = |count: u64| WithHoles {
        whole: &minutes,
        missing: ends(30)..ends(30 + count),
    };
    let known = |count: u64| start.known(&before_the_last_hour(count), ends(125));
    assert!(known(12).is_ok());
    assert_eq!(known(13).unwrap_err(), NotKnown::MinutesMissing(13));
}

#[test]
fn a_locked_day_or_one_whose_evening_is_locked_never_starts() {
    let held = Held::new();
    let locked = |date, expiry| held.start(date, expiry).unwrap_err();
    let september = date!(2026 - 09 - 01);
    assert_eq!(locked(september, september), NoStart::Locked(september));
    let refused = locked(date!(2026 - 12 - 28), date!(2026 - 12 - 29));
    assert_eq!(refused, NoStart::Locked(date!(2026 - 12 - 24)));
    assert_eq!(refused.name(), "locked");
}

#[test]
fn a_free_day_whose_evening_is_kept_unseen_never_starts_and_names_the_evening() {
    let mut held = Held::new();
    let day = |date: Date| CandleDate {
        date,
        spot: true,
        chain: true,
        vix: true,
        futures: false,
    };
    let (shut, free) = (date!(2024 - 12 - 31), date!(2025 - 01 - 01));
    let next = date!(2025 - 01 - 02);
    let calendar = Calendar {
        days: [date!(2024 - 12 - 30), shut, free, next].map(day).to_vec(),
        ..Calendar::default()
    };
    let christmas = [date!(2024 - 12 - 25), date!(2025 - 12 - 25)];
    let listed = christmas.map(|date| HolidayRow {
        date,
        ..holidays()[0]
    });
    held.ground.trading = TradingDays::held(&calendar, Exchange::Nse, &listed);
    assert_eq!(held.ground.trading.before(free), Some(shut));
    assert_eq!(held.start(free, next).unwrap_err(), NoStart::Locked(shut));
    let after = held.start(next, next).unwrap_err();
    assert_ne!(after.name(), "locked", "{after}");
}

#[test]
fn a_day_whose_evening_cannot_be_read_is_unread_and_says_which() {
    let held = Held::new();
    let evening = "1MIN/INDEX/NSE/INDIAVIX/2026/2026-08-27.bin.zst";
    std::fs::remove_file(held.world.candles().join(evening)).unwrap();
    let refused = held.start(DAY, EXPIRY).unwrap_err();
    assert_eq!(refused.name(), "unread");
    assert!(refused.to_string().contains("2026-08-27"), "{refused}");
    let refused = held.start(DAY, date!(2027 - 01 - 05)).unwrap_err();
    assert_eq!(refused.name(), "unread", "{refused}");
}

#[test]
fn a_day_starts_from_the_recorder_s_evening_where_the_candles_have_not_come_and_says_so() {
    let held = Held::new();
    let evening = date!(2026 - 08 - 27);
    assert_eq!(held.start(DAY, EXPIRY).unwrap().recorded_evening, None);
    let closes = levels(evening);
    let open = open_of(evening);
    let frames = closes.iter().zip(0_u64..).skip(1);
    let frames = frames.map(|(level, at)| (open + at * 60 - 1, (*level, 1_400), one_strike()));
    let frames = frames.collect();
    let (archive, _) = seconds_day(evening, EXPIRY, &frames);
    let file = "1MIN/INDEX/NSE/NIFTY/2026/2026-08-27.bin.zst";
    std::fs::remove_file(held.world.candles().join(file)).unwrap();
    assert_eq!(held.start(DAY, EXPIRY).unwrap_err().name(), "unread");
    let candles = held.world.candles();
    let nothing_passed = Answered::default();
    let folders = Folders {
        recorder: Some(archive.path()),
        ..Folders::of_candles(&candles, Asks::ToStart(&nothing_passed))
    };
    let start = held.from(folders, (DAY, EXPIRY)).unwrap();
    assert_eq!(start.recorded_evening, Some(evening));
    assert_eq!(start.pivots.as_ref().unwrap().session, evening);
    let minutes = CandleReplayDay::open_index(&candles, nifty(), DAY, &[LTP]).unwrap();
    let known = start.known(&minutes, ends(31)).unwrap();
    let close = levels(evening)[375] as f64 / 100.0;
    assert_eq!((known.evening().index, known.evening().vix), (close, 14.0));
}

#[test]
fn a_running_day_starts_from_the_index_and_india_vix_of_the_locked_days_before_it() {
    for (date, days_left) in [(RUNNING, 1), (RUNNING_EXPIRY, 0)] {
        let held = Held::of(World::running(date, RUNNING_EXPIRY));
        assert!(!held.world.candles().join("1MIN/CHAIN").exists());
        let day = (date, RUNNING_EXPIRY);
        let running = LaterDay::of(Index::Nifty, date).unwrap();
        let start = held.asked(Asks::ToStartLater(running), day).unwrap();
        assert_eq!((start.day.date, start.day.days_left), (date, days_left));
        assert!(start.behind.knows_lately() && start.behind.alike().len() > 100);
        let volume = Column::Quantity(crate::archive::chain::columns::QuantityField::Volume);
        let traded = [LTP, volume];
        let seconds = DayColumns::open(&held.world.archive(), nifty(), date, &traded).unwrap();
        let known = start.known(&seconds, ends_on(date, 31)).unwrap();
        let before = *dates_to(date.previous_day().unwrap()).last().unwrap();
        let evening = levels(before)[375] as f64 / 100.0;
        assert_eq!(known.evening().index, evening);
        assert_eq!(start.pivots.as_ref().unwrap().session, before);
        let another = date.next_day().unwrap();
        let another = LaterDay::of(Index::Nifty, another).unwrap();
        let another = held.asked(Asks::ToStartLater(another), day);
        assert_eq!(another.unwrap_err(), NoStart::Locked(date));
        let plain = held.asked(Asks::ToStart(&Answered::default()), day);
        let its_evening = plain.map(|start| start.pivots.unwrap().session);
        let shut = date!(2026 - 12 - 24);
        match before == shut {
            true => assert_eq!(its_evening.unwrap_err(), NoStart::Locked(shut)),
            false => assert_eq!(its_evening.unwrap(), before),
        }
    }
}

#[test]
fn every_day_after_the_lock_starts_after_its_close_by_the_minute_and_by_the_second() {
    let held = Held::of(World::after_the_lock());
    let volume = Column::Quantity(crate::archive::chain::columns::QuantityField::Volume);
    let (candles, archive) = (held.world.candles(), held.world.archive());
    for (date, expiry) in LATER {
        let later = LaterDay::of(Index::Nifty, date).unwrap();
        let start = held.asked(Asks::ToStartLater(later), (date, expiry));
        let start = start.unwrap();
        let days_alike = start.behind.alike().len();
        assert!(start.behind.knows_lately() && days_alike > 100, "{date}");
        let before = *dates_to(date.previous_day().unwrap()).last().unwrap();
        assert_eq!(start.pivots.as_ref().unwrap().session, before);
        let minutes = CandleReplayDay::open_index(&candles, nifty(), date, &[LTP]).unwrap();
        let seconds = DayColumns::open(&archive, nifty(), date, &[LTP, volume]).unwrap();
        let known = start.known(&minutes, ends_on(date, 31)).unwrap();
        assert_eq!(start.known(&seconds, ends_on(date, 31)).unwrap(), known);
        assert_eq!(known.evening().index, levels(before)[375] as f64 / 100.0);
    }
}

#[test]
fn the_week_of_a_day_whose_question_passed_is_lent_to_its_start() {
    let dates = [date!(2026 - 12 - 16), date!(2026 - 12 - 24)];
    let method = Method::of(&rule(&[2026]), FORM);
    let answer = Answer {
        question: Question::PathsSinceSep2026,
        method,
        rule_sha256: "a1".to_string(),
        passed: true,
    };
    let passed = Answered::of(&[answer], method);
    let lent = |answered: &Answered| {
        dates.map(|date| IndexLent::of(Index::Nifty, date, Asks::ToStart(answered)).is_some())
    };
    assert_eq!(lent(&passed), [true; 2]);
    assert_eq!(lent(&Answered::default()), [false; 2]);
    let held = Held::of(World::running(RUNNING, RUNNING_EXPIRY));
    let start = held.asked(Asks::ToStart(&passed), (RUNNING, RUNNING_EXPIRY));
    assert_eq!(start.unwrap().day.date, RUNNING);
}

#[derive(Clone, Copy)]
struct Apart {
    index: Option<f64>,
    forward: f64,
    pairs: bool,
}

impl PlayedDay for Apart {
    fn date(&self) -> Date {
        DAY
    }

    fn expiry(&self) -> Option<Date> {
        Some(EXPIRY)
    }

    fn opened(&self, _: u64) -> Option<f64> {
        None
    }

    fn closes(&self, _: u64) -> Closes {
        Closes {
            index: self.index,
            vix: None,
        }
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        let strikes: Vec<f64> = (0..=40).map(|at| 24_000.0 + 50.0 * f64::from(at)).collect();
        let each = |sign: f64| {
            let worth = |strike: &f64| (sign * (self.forward - strike)).max(0.0) + 50.0;
            strikes.iter().map(|strike| Some(worth(strike))).collect()
        };
        let puts: Vec<Option<f64>> = each(-1.0);
        let puts = puts.into_iter().map(|put| put.filter(|_| self.pairs));
        let told = Prices {
            calls: each(1.0),
            puts: puts.collect(),
            strikes: strikes.clone(),
        };
        (open + MINUTE <= ends).then_some(told)
    }
}

#[test]
fn the_money_is_at_the_options_forward_and_at_the_index_while_its_average_is_taken() {
    let held = Held::new();
    let start = held.start(DAY, EXPIRY).unwrap();
    let day = |index: f64, forward: f64| Apart {
        index: Some(index),
        forward,
        pairs: true,
    };
    let at = |day: &Apart, minute: u64| start.money(day, ends(minute));
    assert_eq!(at(&day(25_010.0, 25_056.0), 100), Some(2_505_000));
    assert_eq!(at(&day(25_010.0, 25_014.0), 100), Some(2_500_000));
    assert_eq!(at(&day(25_040.0, 24_990.0), 100), Some(2_500_000));
    let known = day(25_010.0, 25_056.0);
    let first = ends(1) - 55;
    assert_eq!(start.money(&known, first), Some(2_505_000));
    let after_the_index = Apart {
        index: None,
        ..known
    };
    assert_eq!(at(&after_the_index, 370), Some(2_505_000));
    let one_sided = Apart {
        pairs: false,
        ..known
    };
    assert_eq!(at(&one_sided, 100), None);
    let expiry = date!(2026 - 07 - 28);
    let last = held.start(expiry, expiry).unwrap();
    let (from, _) = last.timed.clock.window().unwrap();
    let found = [from, from + 60].map(|second| last.money(&known, second));
    assert_eq!(found, [Some(2_505_000), Some(2_500_000)]);
}
