use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};
use std::sync::OnceLock;
use time::macros::date;

fn numbers() -> Numbers {
    Numbers {
        least_days: 4,
        least_days_to_remember: 8,
        redraws: 50,
        ..Numbers::plan()
    }
}

fn trading(days: &[BendsOfDay]) -> Vec<Date> {
    days.iter().map(|day| day.date).collect()
}

fn bends(truth: f64) -> &'static [BendsOfDay] {
    static HELD: [OnceLock<Vec<BendsOfDay>>; 2] = [OnceLock::new(), OnceLock::new()];
    HELD[usize::from(truth > 0.0)].get_or_init(|| {
        let days = judged(market(truth, 0.0));
        days.iter().map(|day| bends_of(day, 900, false)).collect()
    })
}

fn in_year(year: i32, truth: f64) -> Vec<BendsOfDay> {
    let moved = |day: &BendsOfDay| {
        let mut moved = day.clone();
        moved.date = day.date.replace_year(year).unwrap();
        moved
    };
    bends(truth).iter().map(moved).collect()
}

fn years(truths: &[(i32, f64)]) -> Vec<BendsOfDay> {
    let years = truths.iter();
    years
        .flat_map(|(year, truth)| in_year(*year, *truth))
        .collect()
}

fn made_of(truths: &[(i32, f64)]) -> Vec<YearsBend> {
    let days = years(truths);
    made(&days, &trading(&days), &numbers())
}

fn near(found: Option<f64>, truth: f64) {
    assert!(
        found.is_some_and(|found| (found - truth).abs() < 0.11),
        "{found:?} for {truth}"
    );
}

#[test]
fn each_year_s_number_is_made_from_the_years_before_it_alone() {
    let found = made_of(&[(2020, 0.5), (2021, 0.0)]);
    let named: Vec<i32> = found.iter().map(|held| held.year).collect();
    assert_eq!(named, [2021, 2022]);
    near(found[0].number(), 0.5);
    let every = found[0].of(Slice::Every).unwrap();
    assert_eq!(every.days, 12);
    assert!(every.inside && every.missed_less_by.unwrap() > 0.5);
    let [low, high] = every.range.unwrap();
    assert!(low <= every.number && every.number <= high);
    let other = made_of(&[(2020, 0.5), (2021, 0.5)]);
    assert_eq!(found[0], other[0], "a year's own days enter nothing");
}

#[test]
fn the_memory_that_missed_least_over_the_years_before_is_taken() {
    let truths = [(2018, 0.0), (2019, 0.0), (2020, 0.5), (2021, 0.5)];
    let found = made_of(&truths);
    assert_eq!(found[0].memory, Memory::AllAlike);
    assert_eq!((found[0].days_scored, found[0].sums.len()), (0, 0));
    let last = found.last().unwrap();
    assert_eq!((last.year, last.days_scored), (2022, 36));
    let least = last.sums.iter().min_by(|(_, a), (_, b)| a.total_cmp(b));
    assert_eq!(last.memory, least.unwrap().0);
    assert_eq!(last.with_each.len(), Memory::TRIED.len());
    let own = last.with_each.iter().find(|(held, _)| *held == last.memory);
    assert_eq!(own.unwrap().1, last.number());
}

#[test]
fn a_memory_counts_the_trading_days_that_passed_and_not_the_days_read() {
    let days = in_year(2020, 0.0);
    let every = Rows::of(&days, &trading(&days), Slice::Every);
    let mut trading = trading(&days);
    let last = trading.pop().unwrap();
    let gone = (1..=60).map(|_| last).collect::<Vec<Date>>();
    trading.extend(gone.iter().map(|_| date!(2020 - 06 - 19)));
    trading.sort();
    let longer = Rows::of(&days, &trading, Slice::Every);
    let first = |rows: &Rows| rows.weighed(2021, Memory::Halving(60))[0].0;
    assert!(first(&every) > 0.8, "{}", first(&every));
    assert!(first(&longer) < 0.6, "{}", first(&longer));
}

#[test]
fn too_few_days_make_no_number() {
    let days = &in_year(2020, 0.5)[..3];
    assert_eq!(made(days, &trading(days), &numbers()), []);
}

fn asked(numbers: [Option<(f64, f64)>; 3]) -> Answer {
    let years = ASKED_FOR.into_iter().zip(numbers);
    let held = years.filter_map(|(year, numbers)| {
        let (every, allowed) = numbers?;
        let made = |number| MadeBend {
            number,
            range: None,
            days: 40,
            inside: true,
            missed_less_by: None,
        };
        Some(YearsBend {
            year,
            memory: Memory::AllAlike,
            days_scored: 0,
            sums: Vec::new(),
            with_each: Vec::new(),
            slices: vec![
                (Slice::Every, made(every)),
                (Slice::NoiseAllowed, made(allowed)),
            ],
        })
    });
    answer(&held.collect::<Vec<YearsBend>>())
}

#[test]
fn one_of_the_three_years_at_a_quarter_lets_it_be_judged_and_none_drops_it() {
    let (quarter, below) = (tried(false)[25], tried(false)[24]);
    let low = Some((below, below));
    let judged = [low, Some((quarter, quarter)), Some((0.0, 0.1))];
    assert_eq!(asked(judged), Answer::Judged);
    assert_eq!(asked([Some((0.5, 0.5)), None, None]), Answer::Judged);
    assert_eq!(asked([low, low, Some((-0.3, 0.0))]), Answer::Dropped);
    assert_eq!(asked([low, None, low]), Answer::NotKnown);
    let names = [Answer::Judged, Answer::Dropped, Answer::NotKnown].map(Answer::name);
    assert_eq!(names, ["judged", "dropped", "not_known"]);
}

#[test]
fn a_number_that_only_noise_may_have_pulled_under_the_limit_is_not_known_and_not_dropped() {
    let (quarter, below) = (tried(false)[25], tried(false)[24]);
    let pulled = Some((below, quarter));
    let low = Some((0.0, 0.1));
    assert_eq!(asked([low, pulled, low]), Answer::NotKnown);
    assert_eq!(asked([pulled; 3]), Answer::NotKnown);
}

#[test]
fn a_number_between_two_steps_is_told_closer_by_the_finer_ones() {
    let days = judged(market(0.43, 0.0));
    let of = |finer: bool| {
        let each = days.iter().map(|day| bends_of(day, 900, finer));
        let numbers = Numbers { finer, ..numbers() };
        let held: Vec<BendsOfDay> = each.collect();
        made(&held, &trading(&held), &numbers)[0].number().unwrap()
    };
    let (coarse, finer) = (of(false), of(true));
    let steps = |number: f64, apart: f64| (number / apart - (number / apart).round()).abs();
    assert!(steps(coarse, 0.05) < 1e-9 && steps(finer, 0.05) > 1e-9);
    assert!((coarse - finer).abs() <= 0.05 + 1e-9, "{coarse} {finer}");
    assert!((finer - 0.43).abs() < 0.05, "{finer}");
}
