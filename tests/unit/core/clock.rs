use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField};
use crate::archive::chain::plan::plan_day;
use crate::archive::halt;
use crate::archive::support::{day, fixtures, named};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use time::macros::{date, time};

const FIRST_09_01: u64 = 1_788_234_300;
const SHARE: usize = 160 * 1024 * 1024;
const EXAMPLE_A: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];
const NIFTY_DAYS: [Date; 4] = [
    date!(2026 - 08 - 27),
    date!(2026 - 08 - 31),
    date!(2026 - 09 - 01),
    date!(2026 - 10 - 29),
];

fn source(root: &str, underlying: &str, budget: usize) -> DaySource {
    DaySource {
        archive: fixtures().join(root),
        underlying: named(underlying),
        columns: EXAMPLE_A.to_vec(),
        day_budget_bytes: budget,
    }
}

fn kept(root: &str, underlying: &str, date: &str) -> usize {
    day(root, underlying, date)["kept"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn the_clock_opens_each_day_in_order_with_the_next_one_prefetched() {
    let mut clock = Clock::new(source("archive", "NIFTY", SHARE), NIFTY_DAYS);
    assert_eq!(clock.open_days(), 0);
    let mut seen = Vec::new();
    while let Some((date, opened)) = clock.next_day() {
        let day = opened.unwrap();
        assert_eq!(day.date(), date);
        seen.push((date.to_string(), day.len(), clock.open_days()));
    }
    let want: Vec<(String, usize, usize)> = NIFTY_DAYS
        .iter()
        .enumerate()
        .map(|(k, date)| {
            let open = if k + 1 < NIFTY_DAYS.len() { 2 } else { 1 };
            (
                date.to_string(),
                kept("archive", "NIFTY", &date.to_string()),
                open,
            )
        })
        .collect();
    assert_eq!(seen, want);
    assert!(clock.next_day().is_none());
    assert_eq!(clock.open_days(), 0);
}

#[test]
fn the_clock_never_holds_a_third_day() {
    let mut clock = Clock::new(source("archive", "NIFTY", SHARE), NIFTY_DAYS);
    let first = clock.next_day().unwrap().1.unwrap();
    assert_eq!(clock.open_days(), 2);
    let second = clock.next_day().unwrap().1.unwrap();
    assert_eq!(clock.open_days(), 1, "a third day was prefetched");
    let (first_weak, second_weak) = (Arc::downgrade(&first), Arc::downgrade(&second));
    drop((first, second));
    assert_eq!(
        (first_weak.strong_count(), second_weak.strong_count()),
        (0, 0)
    );
    let (date, third) = clock.next_day().unwrap();
    assert_eq!(
        (date, third.unwrap().date()),
        (NIFTY_DAYS[2], NIFTY_DAYS[2])
    );
    let fourth = clock.next_day().unwrap().1.unwrap();
    assert_eq!(fourth.date(), NIFTY_DAYS[3]);
    assert_eq!(clock.open_days(), 1);
}

#[test]
fn a_missing_or_refused_day_is_reported_and_the_clock_goes_on() {
    let days = [
        date!(2026 - 08 - 27),
        date!(2026 - 08 - 28),
        date!(2026 - 09 - 01),
    ];
    let mut clock = Clock::new(source("archive", "NIFTY", SHARE), days);
    let found: Vec<Result<usize, &'static str>> = std::iter::from_fn(|| clock.next_day())
        .map(|(_, opened)| {
            opened.map(|day| day.len()).map_err(|error| match error {
                ClockError::Day(error) => error.kind(),
                _ => "other",
            })
        })
        .collect();
    let want = [
        Ok(kept("archive", "NIFTY", "2026-08-27")),
        Err("missing"),
        Ok(kept("archive", "NIFTY", "2026-09-01")),
    ];
    assert_eq!(found, want);
    let broken = source("broken/segments_disagree", "NIFTY", SHARE);
    let mut clock = Clock::new(broken, [date!(2026 - 09 - 02)]);
    let refused = clock.next_day().unwrap().1.unwrap_err();
    assert_eq!(
        refused.to_string().split(':').next(),
        Some("the segments' headers disagree")
    );
}

#[test]
fn a_day_over_its_budget_is_refused_before_its_cells_exist() {
    let bytes = 3 * (32 + 101 * 10 * 4) + 8 + 8 * 101;
    let days = [date!(2026 - 10 - 29)];
    let mut tight = Clock::new(source("archive", "NIFTY", bytes - 1), days);
    let refused = tight.next_day().unwrap().1.map(|day| day.len());
    assert_eq!(
        refused,
        Err(ClockError::OverBudget {
            bytes,
            budget: bytes - 1
        })
    );
    let mut enough = Clock::new(source("archive", "NIFTY", bytes), days);
    let day = enough.next_day().unwrap().1.unwrap();
    assert_eq!(day.heap_bytes(), bytes);
}

#[test]
fn the_session_holds_the_captured_seconds_from_its_open_to_before_its_close() {
    let mut clock = Clock::new(source("archive", "NIFTY", SHARE), [date!(2026 - 09 - 01)]);
    let day = clock.next_day().unwrap().1.unwrap();
    assert_eq!(unix_second(day.date(), time!(09:15)), FIRST_09_01);
    let seconds = |open, close| -> Vec<u64> {
        session_frames(&day, open, close)
            .map(|frame| day.second(frame) - FIRST_09_01)
            .collect()
    };
    assert_eq!(
        seconds(time!(09:15:01), time!(09:15:13)),
        [1, 2, 3, 4, 10, 11, 12]
    );
    assert_eq!(
        seconds(time!(09:15), time!(15:30)),
        [0, 1, 2, 3, 4, 10, 11, 12, 13, 14, 15, 16, 17]
    );
    assert!(seconds(time!(09:15:05), time!(09:15:10)).is_empty());
    assert!(seconds(time!(09:15:03), time!(09:15:03)).is_empty());
    assert!(seconds(time!(10:00), time!(09:15)).is_empty());
}

#[test]
fn the_sensex_day_comes_from_its_own_root_with_its_own_chain() {
    let mut clock = Clock::new(source("sensex", "SENSEX", SHARE), [date!(2026 - 10 - 29)]);
    let (date, day) = clock.next_day().unwrap();
    let day = day.unwrap();
    assert_eq!(
        (date, day.underlying(), day.len()),
        (date!(2026 - 10 - 29), named("SENSEX"), 3)
    );
    let axis: Vec<i64> = (0..7).map(|k| 8_170_000 + 10_000 * k).collect();
    for frame in 0..day.len() {
        assert_eq!(day.strikes(frame), axis);
        let spot = day.spot(frame).unwrap();
        assert_eq!(spot, 8_204_500 + frame as i64 + 1);
        let atm = *day
            .strikes(frame)
            .iter()
            .min_by_key(|strike| (*strike - spot).abs())
            .unwrap();
        assert_eq!(atm, 8_200_000);
    }
    assert_eq!(day.expiry_date(), date!(2026 - 10 - 29));
}

const LONG_OPEN: Duration = Duration::from_secs(3);
const PROMPT: Duration = Duration::from_millis(1500);

#[derive(Debug)]
struct SlowOpens {
    slow: Date,
    running: Arc<AtomicUsize>,
}

impl Opens for SlowOpens {
    type Day = Date;

    fn open(&self, date: Date) -> Result<Date, ClockError> {
        self.running.fetch_add(1, Ordering::SeqCst);
        let began = Instant::now();
        while date == self.slow && !halt::halted() && began.elapsed() < LONG_OPEN {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
        Ok(date)
    }
}

fn slow_on(slow: Date) -> (Clock<SlowOpens>, Arc<AtomicUsize>) {
    let running = Arc::new(AtomicUsize::new(0));
    let source = SlowOpens {
        slow,
        running: Arc::clone(&running),
    };
    (Clock::new(source, NIFTY_DAYS), running)
}

#[test]
fn a_stop_while_a_day_opens_ends_the_wait_and_the_open_with_it() {
    let (mut clock, running) = slow_on(NIFTY_DAYS[0]);
    let stop = AtomicBool::new(false);
    let began = Instant::now();
    let opened = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            stop.store(true, Ordering::Relaxed);
        });
        clock.next_day_or_stop(&stop)
    });
    let opened = opened.map(|(date, day)| (date, day.err()));
    assert_eq!(opened, Some((NIFTY_DAYS[0], Some(ClockError::Stopped))));
    assert!(began.elapsed() < PROMPT, "{:?}", began.elapsed());
    drop(clock);
    assert_eq!(running.load(Ordering::SeqCst), 0);
}

#[test]
fn a_clock_dropped_while_it_prefetches_ends_that_open() {
    let (mut clock, running) = slow_on(NIFTY_DAYS[1]);
    let (date, first) = clock.next_day().unwrap();
    assert_eq!(
        (date, first.map(|day| *day)),
        (NIFTY_DAYS[0], Ok(NIFTY_DAYS[0]))
    );
    let began = Instant::now();
    while running.load(Ordering::SeqCst) == 0 && began.elapsed() < LONG_OPEN {
        std::thread::sleep(Duration::from_millis(1));
    }
    let dropping = Instant::now();
    drop(clock);
    assert!(dropping.elapsed() < PROMPT, "{:?}", dropping.elapsed());
    assert_eq!(running.load(Ordering::SeqCst), 0);
}

#[test]
fn a_halted_day_open_reads_no_further() {
    let open = |halted: bool| {
        let flag = Arc::new(AtomicBool::new(halted));
        halt::within(flag, || {
            source("archive", "NIFTY", SHARE).open(NIFTY_DAYS[0])
        })
    };
    assert!(open(true).is_err());
    assert!(open(false).is_ok());
}

#[test]
fn a_halt_between_a_real_days_two_reads_stops_the_second() {
    let source = source("archive", "NIFTY", SHARE);
    let flag = Arc::new(AtomicBool::new(false));
    let opened = halt::within(Arc::clone(&flag), || {
        let files = files_of_day(&source.archive, source.underlying, NIFTY_DAYS[0])?;
        let plan = plan_day(files, &source.columns)?;
        flag.store(true, Ordering::Relaxed);
        plan.build()
    });
    match opened {
        Err(refused) => assert!(refused.to_string().contains(halt::HALTED), "{refused}"),
        Ok(_) => panic!("the second read went on past the halt"),
    }
}

#[test]
fn a_day_not_prefetched_is_counted_cold() {
    let mut held_clock = Clock::new(source("archive", "NIFTY", SHARE), NIFTY_DAYS);
    let first = held_clock.next_day().unwrap().1.unwrap();
    let second = held_clock.next_day().unwrap().1.unwrap();
    let third = held_clock.next_day().unwrap().1.unwrap();
    assert_eq!(
        (first.date(), second.date(), third.date()),
        (NIFTY_DAYS[0], NIFTY_DAYS[1], NIFTY_DAYS[2])
    );
    assert_eq!(held_clock.days_opened_cold(), 1);
    let mut released_clock = Clock::new(source("archive", "NIFTY", SHARE), NIFTY_DAYS);
    while let Some((_, opened)) = released_clock.next_day() {
        drop(opened.unwrap());
    }
    assert_eq!(released_clock.days_opened_cold(), 0);
}
