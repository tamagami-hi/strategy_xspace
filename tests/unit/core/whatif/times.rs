use super::*;
use crate::whatif::alone::Needed;
use crate::whatif::bends_read::NO_BENDS;
use crate::whatif::form::Shape;
use crate::whatif::made::{Held, Market, Truth};
use crate::whatif::make::tests::{small, years};
use crate::whatif::rules::TIMES;
use std::sync::OnceLock;
use time::macros::date;

pub(super) fn market(truth: Truth, (kept, drift): (f64, f64)) -> Vec<Judged> {
    let held = Held::of(Market {
        kept,
        drift,
        ..Market::of(truth, years())
    });
    spread(4, &held.market.days(), |day| {
        Judged::read(*day, &held.market.frames(day), &held.known()).unwrap()
    })
}

pub(super) fn drifting() -> Numbers {
    Numbers {
        drifts: 5,
        ..small()
    }
}

fn plain(time: usize, drift: i32) -> Step {
    Step {
        time,
        drift,
        bend: None,
    }
}

pub(super) fn read(days: &[Judged], numbers: &Numbers, tried: &Tried) -> Vec<DayTimes> {
    spread(4, days, |day| day_times(day, numbers, tried))
}

fn making<'a>(numbers: &'a Numbers, tried: &'a Tried, threads: usize) -> Making<'a> {
    Making {
        bends: &NO_BENDS,
        numbers,
        tried,
        ranges: Ranges::Drawn,
        threads,
    }
}

fn found(days: &[Judged], year: i32) -> (Times, Times) {
    let numbers = drifting();
    let tried = Tried::drifts(&numbers);
    let first = making(&numbers, &tried, 4).drifts(&read(days, &numbers, &tried), year);
    let tried = Tried::times(&Needed::by(std::slice::from_ref(&first)));
    let times = making(&numbers, &tried, 4).with(&read(days, &numbers, &tried), &first);
    (first, times)
}

#[test]
fn every_year_is_made_in_both_passes_from_two_readings_of_its_days() {
    let held = market(BLEND, (0.6, 0.0));
    let numbers = drifting();
    let mut times = Vec::new();
    let mut readings = Vec::new();
    for tried in [Tried::drifts(&numbers), Tried::drifts_after(&numbers, &[])] {
        let made = made_in_passes((&numbers, &NO_BENDS, 3), &tried, |tried| {
            readings.push(tried.clone());
            read(&held, &numbers, tried)
        });
        times.push(made);
    }
    let (_, own) = found(&held, 2021);
    assert_eq!(times[0].iter().find(|made| made.year == 2021), Some(&own));
    assert_eq!(times[0].len(), 3);
    assert_eq!(readings.len(), 4);
    let none = times[1].iter().all(|made| {
        let mut every = places().map(|(after, group)| made.at(after, group));
        every.all(|made| made.is_none())
    });
    assert!(none, "nothing is tried, nothing is made");
}

pub(super) const BLEND: Truth = Truth::Blend {
    fall: 0.5,
    rise: 1.0,
};

fn between() -> &'static [DayTimes] {
    static DAYS: OnceLock<Vec<DayTimes>> = OnceLock::new();
    DAYS.get_or_init(|| {
        let numbers = drifting();
        read(
            &market(BLEND, (0.6, 0.0)),
            &numbers,
            &Tried::drifts(&numbers),
        )
    })
}

fn made_of(days: &[DayTimes], year: i32, threads: usize) -> Times {
    let numbers = drifting();
    making(&numbers, &Tried::drifts(&numbers), threads).drifts(days, year)
}

const GROUPS: [Group; 2] = [Group::ExpiryDay, Group::OneLeft];

#[test]
fn the_making_finds_the_market_s_own_time_dial_and_drift_whatever_answers_a_move() {
    let markets = [
        (Truth::Moves, (0.0, 0.0)),
        (Truth::Moves, (0.0, 0.3)),
        (BLEND, (0.6, -0.2)),
        (
            Truth::Slope {
                fall: 2.0,
                rise: 1.0,
            },
            (0.3, 0.4),
        ),
        (
            Truth::Blend {
                fall: 1.0,
                rise: 1.0,
            },
            (1.0, 0.0),
        ),
    ];
    for (truth, own) in markets {
        let (first, times) = found(&market(truth, own), 2021);
        for group in GROUPS {
            let made = times.at(After::Sixty, group).unwrap();
            let found = made.alone();
            assert!((found.time - own.0).abs() < 0.11, "{truth:?} {made:?}");
            assert!((found.drift - own.1).abs() < 0.11, "{truth:?} {made:?}");
            assert_eq!(made.days, 24);
            let drift = first.at(After::Sixty, group).unwrap();
            assert_eq!(drift.step.drift, made.step.drift);
            assert_eq!(drift.drift_range, made.drift_range);
            let ranges = [
                (made.time_range, found.time),
                (made.drift_range, found.drift),
            ];
            for (range, value) in ranges {
                let [low, high] = range.unwrap();
                assert!(low <= value && value <= high, "{made:?}");
                assert!(high - low < 0.31, "{truth:?} {group:?}: {made:?}");
            }
        }
    }
}

#[test]
fn a_tested_year_s_own_days_never_enter_its_time_dial() {
    let mut spoilt = between().to_vec();
    for day in spoilt.iter_mut().filter(|day| day.date.year() >= 2020) {
        for cell in day.cells.values_mut() {
            cell.errors.reverse();
        }
    }
    let of = |days: &[DayTimes], year| made_of(days, year, 3);
    assert_eq!(of(&spoilt, 2020), of(between(), 2020));
    assert_ne!(of(&spoilt, 2021), of(between(), 2021));
}

#[test]
fn a_pair_that_ends_in_the_settlement_s_last_half_hour_makes_no_time_dial() {
    let held = Held::of(Market::of(BLEND, years()));
    let day = held.market.days()[1];
    let judged = Judged::read(day, &held.market.frames(&day), &held.known()).unwrap();
    let mut makes: BTreeMap<Key, bool> = BTreeMap::new();
    judged.each_pair(small().times_every, &mut Missed::new(), |pair| {
        *makes.entry(pair.key).or_default() |= pair.makes;
    });
    let numbers = small();
    let cells = day_times(&judged, &numbers, &Tried::drifts(&numbers)).cells;
    let found: Vec<Key> = cells.into_keys().collect();
    let expected: Vec<Key> = makes
        .iter()
        .filter(|held| *held.1)
        .map(|held| *held.0)
        .collect();
    assert_eq!(found, expected);
    assert!(makes.keys().any(|key| key.after == After::Close));
    assert!(found.iter().all(|key| key.after != After::Close));
}

const LATE: Key = Key {
    after: After::Close,
    group: Group::OneLeft,
    way: Way::Fall,
};

fn cell(errors: Vec<f32>) -> TimesCell {
    TimesCell {
        errors,
        height: 0.01,
        hour: 0.125,
    }
}

fn made_up(at: u8, rows: Vec<(Way, Vec<f32>)>) -> DayTimes {
    DayTimes {
        date: date!(2019 - 03 - 01).replace_day(at).unwrap(),
        cells: rows
            .into_iter()
            .map(|(way, errors)| (Key { way, ..LATE }, cell(errors)))
            .collect(),
    }
}

fn all_but_one(tried: &Tried, numbers: &Numbers, wanted: (Step, Shape, usize)) -> Vec<f32> {
    let candidates = tried.at(LATE.after, LATE.group).iter();
    let each = candidates.flat_map(|held| {
        (0..numbers.coarse.len()).map(move |answer| (held.step, held.shape, answer))
    });
    each.map(|held| if held == wanted { 1.0 } else { 9.0 })
        .collect()
}

#[test]
fn falls_and_rises_share_one_drift_and_a_day_counts_once() {
    let numbers = drifting();
    let tried = Tried::drifts(&numbers);
    let row = |drift: i32, answer: usize| {
        let step = plain(4, drift);
        all_but_one(&tried, &numbers, (step, Shape::Slope, answer))
    };
    let mut days: Vec<DayTimes> = (1..=4)
        .map(|at| made_up(at, vec![(Way::Fall, row(30, 1)), (Way::Rise, row(30, 5))]))
        .collect();
    let of = |days: &[DayTimes]| {
        let made = making(&numbers, &tried, 1).drifts(days, 2020);
        let made = made.at(LATE.after, LATE.group)?;
        assert_eq!((made.step.time, made.time_range), (4, Some([0.4; 2])));
        Some((made.step.drift, made.drift_range.unwrap(), made.days))
    };
    assert_eq!(of(&days), None, "four days are fewer than five");
    days.push(made_up(5, vec![(Way::Fall, row(30, 1))]));
    assert_eq!(of(&days), Some((30, [0.3; 2], 5)));
    let rises = |from: u8, to: u8| -> Vec<DayTimes> {
        let of = |at| made_up(at, vec![(Way::Rise, row(-50, 2))]);
        (from..=to).map(of).collect()
    };
    days.extend(rises(6, 13));
    assert_eq!(of(&days).unwrap().0, 30, "8 rises against 5 falls");
    days.extend(rises(14, 16));
    assert_eq!(of(&days).unwrap().0, -50, "11 rises against 5 falls");
}

#[test]
fn the_time_dial_is_searched_at_its_year_s_own_drift_alone_and_keeps_that_drift_s_range() {
    let numbers = small();
    let first = [Times::alike(2020, (0, 20)), Times::alike(2021, (6, -10))];
    let tried = Tried::times(&Needed::by(&first));
    let held = tried.at(LATE.after, LATE.group);
    assert_eq!(held.len(), 2 * TIMES.len() * Shape::ALL.len());
    assert!(held.iter().all(|held| [20, -10].contains(&held.step.drift)));
    let row = |time: usize, drift: i32| {
        let wanted = (plain(time, drift), Shape::Blend, 2);
        all_but_one(&tried, &numbers, wanted)
    };
    let other = (plain(9, -10), Shape::Slope, 2);
    let other = all_but_one(&tried, &numbers, other);
    let days: Vec<DayTimes> = (1..=9)
        .map(|at| match at {
            1..=5 => made_up(at, vec![(Way::Fall, row(3, -10))]),
            6 | 7 => made_up(at, vec![(Way::Fall, row(7, 20))]),
            _ => made_up(at, vec![(Way::Fall, other.clone())]),
        })
        .collect();
    for (year, (time, drift)) in first.iter().zip([(7, 20), (3, -10)]) {
        let made = making(&numbers, &tried, 1).with(&days, year);
        let made = made.at(LATE.after, LATE.group).unwrap();
        assert_eq!(made.step, plain(time, drift));
        assert_eq!(made.drift_range, None);
        assert_eq!(made.time_range.unwrap()[1], TIMES[time]);
    }
}

#[test]
fn every_year_after_the_first_day_s_has_a_drift_from_the_days_before_it() {
    let numbers = drifting();
    let tried = Tried::drifts(&numbers);
    let making = making(&numbers, &tried, 3);
    let every = making.every_year(between());
    let years: Vec<i32> = every.iter().map(|times| times.year).collect();
    assert_eq!(years, [2020, 2021, 2022]);
    assert_eq!(every[1], making.drifts(between(), 2021));
    assert!(making.every_year(&[]).is_empty());
}

#[test]
fn the_time_dials_are_the_same_on_one_thread_and_on_three() {
    let by = |threads| made_of(between(), 2021, threads);
    assert_eq!(by(1), by(3));
}

#[test]
fn the_least_between_coarse_answers_is_read_from_a_curve_through_the_three_around_it() {
    let bowl = |answers: &[f64]| -> f64 {
        let sums: Vec<f64> = answers
            .iter()
            .map(|answer| 7.0 + 3.0 * (answer - 1.4).powi(2))
            .collect();
        lowest_between(answers, &sums)
    };
    for answers in [[0.0, 1.0, 2.0, 4.0], [-1.0, 1.0, 1.5, 9.0]] {
        assert!((bowl(&answers) - 7.0).abs() < 1e-9, "{answers:?}");
    }
    let of = |sums: [f64; 3]| lowest_between(&[0.0, 1.0, 2.0], &sums);
    assert_eq!(of([3.0, 4.0, 5.0]), 3.0);
    assert_eq!(of([5.0, 4.0, 3.0]), 3.0);
    assert_eq!(of([4.0, 4.0, 4.0]), 4.0);
}

#[test]
fn of_equals_the_drift_nearest_nothing_is_taken() {
    let numbers = drifting();
    let tried = Tried::drifts(&numbers);
    let held = tried.at(LATE.after, LATE.group);
    let mut sums = Sums::new(&numbers, held);
    assert_eq!(sums.best(|_| true), Some(held[0]));
    sums.by_way[1].fill(1.0);
    let at = 3 * 6 + 2;
    sums.by_way[1][at * numbers.coarse.len()] = 0.0;
    assert_eq!(sums.best(|_| true), Some(held[at]));
    assert_eq!(sums.best(|held| held.step.drift < 0), Some(held[2 * 6]));
    assert_eq!(sums.best(|_| false), None);
}

#[test]
fn a_drift_is_told_in_points_of_yearly_volatility_an_hour_and_whether_its_range_holds_none() {
    let held: Vec<DayTimes> = (1..=4)
        .map(|at| made_up(at, vec![(Way::Fall, vec![1.0])]))
        .collect();
    let rows: Vec<DayRows<'_>> = held
        .iter()
        .map(|day| day.rows(LATE.after, LATE.group))
        .collect();
    let of = |drift| {
        points_an_hour(
            &rows,
            Alone {
                time: 0.0,
                drift,
                bend: None,
            },
        )
    };
    let year = 100.0 * 0.01 * 250.0_f64.sqrt();
    assert!((of(0.4) - year * (0.05_f64.exp() - 1.0)).abs() < 1e-12);
    assert!((of(-0.4) - year * ((-0.05_f64).exp() - 1.0)).abs() < 1e-12);
    assert_eq!(of(0.0), 0.0);
}

#[test]
fn a_day_s_cell_knows_its_smile_s_height_and_the_clock_of_an_hour() {
    let held = Held::of(Market::of(Truth::Moves, years()));
    let day = held.market.days()[0];
    let judged = Judged::read(day, &held.market.frames(&day), &held.known()).unwrap();
    let numbers = small();
    let cells = day_times(&judged, &numbers, &Tried::drifts(&numbers)).cells;
    let mut seen = 0;
    judged.each_pair(numbers.times_every, &mut Missed::new(), |pair| {
        seen += u32::from(pair.key.after == After::Sixty);
    });
    let of = |after| {
        let key = |way| Key { after, way, ..LATE };
        let cell = Way::ALL.into_iter().find_map(|way| cells.get(&key(way)));
        cell.unwrap()
    };
    let (hour, fast) = (of(After::Sixty), of(After::Five));
    assert!(seen > 3);
    assert!((hour.height - 0.0085).abs() < 1e-4, "{}", hour.height);
    let twelve_slots = 12.0 * 0.0008_f64.powi(2);
    let usual_day = 75.0 * 0.0008_f64.powi(2) + 0.0035_f64.powi(2);
    let expected = twelve_slots / usual_day;
    assert!((hour.hour - expected).abs() < 1e-3, "{}", hour.hour);
    assert!((fast.hour - expected).abs() < 1e-3, "{}", fast.hour);
}

#[test]
fn a_time_dial_is_inside_its_search_between_nothing_and_all_of_it() {
    let inside = |time| {
        let made = Times::alike(2023, (time, 0)).at(After::Sixty, Group::ExpiryDay);
        made.unwrap().time_inside
    };
    let found: Vec<bool> = (0..TIMES.len()).map(inside).collect();
    let mut wanted = [true; TIMES.len()];
    (wanted[0], wanted[TIMES.len() - 1]) = (false, false);
    assert_eq!(found, wanted);
}
