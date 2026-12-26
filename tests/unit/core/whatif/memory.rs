use super::*;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::clock::{Clock, Past};
use crate::whatif::days::Index;
use crate::whatif::past_day::{NightKind, PastDay};
use crate::whatif::spot::tests::sessions;
use time::Weekday;
use time::macros::{date, time};

const SLOTS: usize = 75;
const LEAST: LeastDays = LeastDays {
    usual: 20,
    scored: 100,
    auctions: 1,
    nights: 1,
};

fn known(squares: &[f64]) -> Squares {
    squares.iter().copied().map(Some).collect()
}

fn after_the_opening(slots: &[Option<f64>]) -> Squares {
    [&[Some(9.0); OPENING_SLOTS], slots].concat()
}

fn missed(usual: &[Option<f64>], day: &[Option<f64>]) -> Option<f64> {
    miss(&after_the_opening(usual), &after_the_opening(day))
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

fn weekdays(from: Date, to: Date) -> impl Iterator<Item = Date> {
    let days = std::iter::successors(Some(from), |day| day.next_day());
    let weekend = |day: &Date| matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday);
    days.take_while(move |day| *day <= to)
        .filter(move |day| !weekend(day))
}

fn morning_of(date: Date, turns: Date) -> f64 {
    match date < turns {
        true => 1.0,
        false => 3.0,
    }
}

fn market(turns: Date) -> Vec<PastDay> {
    let mut dice = SplitMix64::new(7);
    let days = weekdays(date!(2021 - 01 - 01), date!(2025 - 12 - 31)).map(|date| {
        let slots = (0..SLOTS).map(|slot| {
            let usual = match slot < 25 {
                true => morning_of(date, turns),
                false => 1.0,
            };
            Some(0.001 * (usual * dice.below(2_000) as f64 / 1_000.0).sqrt())
        });
        PastDay {
            date,
            vix: 12.0,
            night: Some((NightKind::Ordinary, 0.004)),
            slots: slots.collect(),
            averaging_opens: Vec::new(),
            auction: None,
        }
    });
    days.collect()
}

const NEVER: Date = Date::MAX;
const TURNS: Date = date!(2023 - 01 - 02);

fn memories(rows: Vec<PastDay>, least: LeastDays) -> Vec<Memory> {
    let years = Past::new(rows, least).memories();
    years.into_iter().map(|year| year.memory).collect()
}

#[test]
fn a_halving_memory_gives_a_day_half_the_weight_of_one_so_many_days_younger() {
    let mut usual = Usual::default();
    for day in [[1.0, 8.0], [3.0, 2.0], [5.0, 5.0]] {
        usual.learn(&known(&day), Memory::Halving(1));
    }
    let slots = usual.slots();
    near(slots[0].unwrap(), (0.25 + 1.5 + 5.0) / 1.75);
    near(slots[1].unwrap(), (2.0 + 1.0 + 5.0) / 1.75);
    let mut slow = Usual::default();
    slow.learn(&known(&[4.0]), Memory::Halving(250));
    for _ in 0..250 {
        slow.learn(&known(&[0.0]), Memory::Halving(250));
    }
    near(slow.slots[0].0, 2.0);
}

#[test]
fn a_slot_that_did_not_trade_changes_no_mean_and_one_never_seen_has_none() {
    for memory in Memory::TRIED {
        let mut usual = Usual::default();
        usual.learn(&vec![Some(2.0), None], memory);
        usual.learn(&vec![None, None, Some(6.0)], memory);
        let slots = usual.slots();
        near(slots[0].unwrap(), 2.0);
        assert_eq!(slots[1], None, "{memory:?}");
        near(slots[2].unwrap(), 6.0);
    }
}

#[test]
fn the_miss_of_a_day_is_told_by_the_shares_of_its_slots_and_not_by_its_size() {
    let usual = known(&[1.0, 3.0]);
    let by_hand = (0.5 / 0.25 + 0.25_f64.ln() + 0.5 / 0.75 + 0.75_f64.ln()) / 2.0;
    let missed = |usual: &[f64], day: &[f64]| missed(&known(usual), &known(day)).unwrap();
    near(missed(&[1.0, 3.0], &[2.0, 2.0]), by_hand);
    near(missed(&[1.0, 3.0], &[70.0, 70.0]), by_hand);
    near(missed(&[5.0, 15.0], &[2.0, 2.0]), by_hand);
    let right = missed(&[1.0, 3.0], &[1.0, 3.0]);
    assert!(right < by_hand, "the right shares miss least");
    let wild = [vec![Some(0.0); OPENING_SLOTS], usual].concat();
    let day = after_the_opening(&known(&[2.0, 2.0]));
    near(miss(&wild, &day).unwrap(), by_hand);
}

#[test]
fn the_miss_reads_only_the_slots_both_sides_know_and_refuses_a_day_without_any() {
    let usual = [Some(1.0), Some(3.0), None, Some(9.0)];
    let day = [Some(2.0), Some(2.0), Some(5.0), None];
    let alone = missed(&usual[..2], &day[..2]);
    assert!(alone.is_some());
    assert_eq!(missed(&usual, &day), alone);
    assert_eq!(missed(&usual, &[None; 4]), None);
    let stood = [Some(0.0); 2];
    assert_eq!(missed(&usual[..2], &stood), None, "a day that stood");
    assert!(missed(&usual[..2], &[Some(0.0), Some(1.0)]).is_some());
    let never_moved = [Some(0.0), Some(1.0)];
    assert_eq!(missed(&never_moved, &day[..2]), None);
}

#[test]
fn a_market_whose_day_changes_is_remembered_shorter_from_the_year_after() {
    let found = memories(market(TURNS), LEAST);
    let short = |memory: &Memory| matches!(memory, Memory::Halving(..=250));
    assert_eq!(found.len(), 5);
    assert!(!found[..3].iter().any(short), "{found:?}");
    assert!(found[3..].iter().all(short), "{found:?}");
    let long = memories(market(NEVER), LEAST);
    assert!(!long.iter().any(short), "{long:?}");
}

#[test]
fn a_year_with_too_few_scored_days_before_it_remembers_every_day_alike() {
    let rows = || market(date!(2021 - 06 - 01));
    let of = |scored| Past::new(rows(), LeastDays { scored, ..LEAST }).memories();
    let years = of(100);
    let before: Vec<usize> = years.iter().map(|year| year.days_scored).collect();
    assert_eq!(before[..3], [0, 261 - 100, 261 + 260 - 100]);
    assert_eq!((years[0].memory, years[0].year), (Memory::AllAlike, 2021));
    assert_eq!(years[0].mean_misses, []);
    assert_eq!(years[1].mean_misses.len(), Memory::TRIED.len());
    assert_ne!(years[1].memory, Memory::AllAlike);
    let few = of(131);
    assert_eq!((few[1].days_scored, few[1].memory), (130, Memory::AllAlike));
    assert_ne!(few[2].memory, Memory::AllAlike);
}

#[test]
fn a_day_that_cannot_be_scored_is_counted_apart_and_chooses_nothing() {
    let mut rows = market(TURNS);
    let plain = Past::new(rows.clone(), LEAST).memories();
    rows[200].slots = vec![None; SLOTS];
    rows[201].slots = vec![Some(0.0); SLOTS];
    let found = Past::new(rows, LEAST).memories();
    let counted = |year: &YearsMemory| (year.days_scored, year.days_not_scored);
    assert_eq!(counted(&plain[1]), (161, 0));
    assert_eq!(counted(&found[1]), (159, 2));
}

#[test]
fn where_two_memories_miss_alike_the_longer_one_is_taken() {
    let day = |date| (date, known(&[1.0; SLOTS]));
    let days = weekdays(date!(2021 - 01 - 01), date!(2022 - 12 - 31)).map(|date| {
        let (date, slots) = day(date);
        DaySquares {
            date,
            slots,
            averaging_opens: Vec::new(),
        }
    });
    let years = Memories::of(days.collect(), LEAST).each_year();
    assert_eq!(years[1].days_scored, 161);
    let misses: Vec<f64> = years[1].mean_misses.iter().map(|(_, miss)| *miss).collect();
    assert_eq!(misses, [misses[0]; Memory::TRIED.len()]);
    assert_eq!(years[1].memory, Memory::AllAlike);
}

#[test]
fn a_later_day_changes_no_earlier_year_s_memory_and_no_earlier_clock() {
    let later = date!(2024 - 03 - 01);
    let mut changed = market(TURNS);
    for row in changed.iter_mut().filter(|row| row.date >= later) {
        row.slots.reverse();
        row.slots[40] = Some(0.09);
    }
    let [one, other] = [market(TURNS), changed].map(|rows| Past::new(rows, LEAST));
    let [first, second] = [one.memories(), other.memories()];
    assert_eq!(first[..4], second[..4], "2021 to 2024");
    assert_ne!(first[4], second[4], "2025 has read them");
    for day in [date!(2023 - 05 - 02), date!(2024 - 02 - 29), later] {
        let clock = |past| Clock::for_day(past, &[day], Index::Nifty, &sessions()).unwrap();
        assert_eq!(clock(&one), clock(&other), "{day}");
    }
}

#[test]
fn a_shorter_memory_moves_the_day_s_shape_and_leaves_the_day_and_the_night_their_weight() {
    let never = LeastDays {
        scored: usize::MAX,
        ..LEAST
    };
    let [learns, alike] = [LEAST, never].map(|least| Past::new(market(TURNS), least));
    let day = date!(2024 - 06 - 03);
    let next = date!(2024 - 06 - 04);
    let clock = |past| Clock::for_day(past, &[day, next], Index::Nifty, &sessions()).unwrap();
    let [learns, alike] = [clock(&learns), clock(&alike)];
    let at = |date, time| crate::clock::unix_second(date, time);
    let [open, noon, close] = [time!(9:15), time!(11:20), time!(15:30)].map(|time| at(day, time));
    let morning = |clock: &Clock| clock.between(open, noon) / clock.between(open, close);
    let real = 75.0 / 125.0;
    assert!((morning(&learns) / real - 1.0).abs() < 0.05);
    assert!((morning(&alike) / real - 1.0).abs() > 0.15);
    near(learns.between(open, close), alike.between(open, close));
    let opens = at(next, time!(9:15));
    near(learns.between(close, opens), alike.between(close, opens));
}

#[test]
fn a_year_that_remembers_every_day_alike_has_the_clock_of_the_plain_means_to_the_byte() {
    let never = LeastDays {
        scored: usize::MAX,
        ..LEAST
    };
    let [learns, alike] = [LEAST, never].map(|least| Past::new(market(TURNS), least));
    assert_eq!(learns.memories()[1].memory, Memory::AllAlike);
    assert_eq!(learns.clone().every_day_alike(), alike, "in every year");
    assert_ne!(learns, alike);
    let clock = |past| {
        let day = date!(2022 - 09 - 01);
        Clock::for_day(past, &[day], Index::Nifty, &sessions()).unwrap()
    };
    assert_eq!(clock(&learns), clock(&alike));
}

#[test]
fn the_minutes_that_open_the_averaging_are_remembered_as_long_as_the_slots() {
    let opening = |date: Date| match date < TURNS {
        true => [1.0; 5],
        false => [6.0, 1.0, 1.0, 1.0, 1.0],
    };
    let days: Vec<DaySquares> = market(TURNS)
        .iter()
        .map(|day| DaySquares {
            averaging_opens: known(&opening(day.date)),
            ..day.squares()
        })
        .collect();
    let every = Memories::of(days.clone(), LEAST);
    let (before, year) = (days.len(), 2026);
    let memory = every.of_the_year(year);
    assert_ne!(memory, Memory::AllAlike);
    let first = |since: usize| match days[before - 1 - since].date < TURNS {
        true => (1.0, 5.0),
        false => (6.0, 10.0),
    };
    let by_hand = |memory: Memory| {
        let (mut first_minute, mut slot) = (0.0, 0.0);
        for since in 0..before {
            let (minute, whole) = first(since);
            first_minute += memory.weight(since) * minute;
            slot += memory.weight(since) * whole;
        }
        first_minute / slot
    };
    let shares = every.averaging_opens(before, year).unwrap();
    near(shares[0], by_hand(memory));
    near(shares.iter().sum(), 1.0);
    let too_few = LeastDays {
        scored: usize::MAX,
        ..LEAST
    };
    let alike = Memories::of(days.clone(), too_few);
    let alike = alike.averaging_opens(before, year).unwrap();
    near(alike[0], by_hand(Memory::AllAlike));
    assert!(alike[0] < shares[0]);
    let told = every.each_year();
    let before_2025 = days.partition_point(|day| day.date.year() < 2025);
    let of_2025 = every.averaging_opens(before_2025, 2025);
    assert_eq!((told[4].year, &told[4].averaging_opens), (2025, &of_2025));
    assert_eq!(
        told[0].averaging_opens, None,
        "no day before the first year"
    );
    assert_eq!(every.averaging_opens(0, year), None);
}
