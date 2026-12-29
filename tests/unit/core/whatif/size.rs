use super::*;
use crate::whatif::walk::tests::{A_MINUTE, Bell, trading, walked};
use time::Date;
use time::macros::date;

fn dates(count: usize) -> Vec<Date> {
    crate::whatif::made::weekdays(date!(2021 - 01 - 04), count)
}

fn last_moves(logs: &[f64], vix: f64) -> (f64, f64) {
    let from = logs.len().saturating_sub(61);
    let last = &logs[from..];
    let usual = vix / 100.0 * A_MINUTE;
    let squares: f64 = last.windows(2).map(|two| (two[1] - two[0]).powi(2)).sum();
    let steps = (last.len() - 1).max(1) as f64;
    let size = (squares / steps).sqrt() / usual;
    (
        size,
        (last[last.len() - 1] - last[0]) / usual / steps.sqrt(),
    )
}

pub(crate) fn walks_of(count: usize, seed: u64, size: impl Fn(f64, &[f64], f64) -> f64) -> Walks {
    let dates = dates(count);
    let trading = trading(&dates);
    let mut bell = Bell::new(seed);
    let mut walks = Walks::default();
    for date in dates {
        let vix = 14.0 * (0.2 * bell.drawn()).exp();
        let day = (0.3 * bell.drawn()).exp();
        let walk = walked(date, vix, &mut bell, |logs| size(day, logs, vix));
        walks.add(walk, &trading);
    }
    walks
}

fn stand<'a>(walk: &'a Walk, at: usize, lately: Option<Lately>) -> Stand<'a> {
    Stand {
        logs: walk.logs(),
        at,
        vix: walk.vix(at).unwrap(),
        lately,
    }
}

fn told(formula: &SizeFormula, walks: &Walks, at: usize) -> Vec<(f64, f64)> {
    let days = walks.days().iter().enumerate();
    let read = days.filter_map(|(place, walk)| {
        let lately = formula.usual().lately(walks.week_before(place)?);
        let stand = stand(walk, at, lately);
        let usual = stand.vix * stand.vix * formula.usual().between(at, 375);
        let came = walk.squares(at, 375) / usual;
        Some((formula.size(&stand) / stand.vix, came.sqrt()))
    });
    read.collect()
}

fn likeness(pairs: &[(f64, f64)]) -> f64 {
    let logs: Vec<(f64, f64)> = pairs.iter().map(|(a, b)| (a.ln(), b.ln())).collect();
    let count = logs.len() as f64;
    let mean = |of: fn(&(f64, f64)) -> f64| logs.iter().map(of).sum::<f64>() / count;
    let (a, b) = (mean(|two| two.0), mean(|two| two.1));
    let sum =
        |of: &dyn Fn(f64, f64) -> f64| logs.iter().map(|two| of(two.0 - a, two.1 - b)).sum::<f64>();
    sum(&|a, b| a * b) / (sum(&|a, _| a * a) * sum(&|_, b| b * b)).sqrt()
}

#[test]
fn a_day_that_is_wild_so_far_is_told_wild_and_the_later_the_surer() {
    let learnt = walks_of(400, 1, |day, _, _| day);
    let formula = SizeFormula::made(&learnt, 120, true).unwrap();
    let unseen = walks_of(300, 2, |day, _, _| day);
    let (morning, noon) = (told(&formula, &unseen, 30), told(&formula, &unseen, 210));
    let (early, late) = (likeness(&morning), likeness(&noon));
    assert!(early > 0.8 && late > early, "{early} {late}");
    let share: f64 = noon.iter().map(|(told, came)| (told / came).ln()).sum();
    assert!((share / noon.len() as f64).abs() < 0.03, "{share}");
    let nothing = walks_of(400, 3, |_, _, _| 1.0);
    let formula = SizeFormula::made(&nothing, 120, true).unwrap();
    let told = told(&formula, &nothing, 210);
    assert!(told.iter().all(|(told, _)| (0.9..1.1).contains(told)));
}

#[test]
fn where_falls_stir_the_market_a_fall_is_told_larger_than_a_rise() {
    let after = |_: f64, logs: &[f64], vix: f64| {
        let (_, went) = last_moves(logs, vix);
        1.0 + 0.4 * (-went).max(0.0)
    };
    let formula = SizeFormula::made(&walks_of(500, 4, after), 60, false).unwrap();
    let mut bell = Bell::new(5);
    let flat = walked(date!(2023 - 01 - 02), 14.0, &mut bell, |_| 1.0);
    let leaning = |by: f64| {
        let lean = |(at, log): (usize, &f64)| log + by * at as f64;
        let logs: Vec<f64> = flat.logs().iter().enumerate().map(lean).collect();
        let of = Stand {
            logs: &logs,
            ..stand(&flat, 200, None)
        };
        formula.size(&of)
    };
    let by = 0.14 * A_MINUTE / 60.0_f64.sqrt() * 2.0;
    let (fallen, risen) = (leaning(-by), leaning(by));
    assert!(fallen > 1.3 * risen, "{fallen} {risen}");
}

#[test]
fn a_day_that_forgets_in_the_afternoon_is_told_so_by_the_hour() {
    let forgets = |day: f64, logs: &[f64], _: f64| if logs.len() < 120 { day } else { 1.0 };
    let made = SizeFormula::made(&walks_of(500, 11, forgets), 60, false).unwrap();
    let remembers = |at: usize| {
        let of = |number: usize| made.numbers[number] + hour_of(at) * made.numbers[number + ASKED];
        of(LAST_HOUR) + of(SO_FAR)
    };
    let (early, late) = (remembers(30), remembers(330));
    assert!(early > 0.3 && late < early - 0.3, "{early} {late}");
}

#[test]
fn the_opening_price_moves_no_size_and_the_second_minute_does() {
    let walks = walks_of(200, 6, |day, _, _| day);
    let formula = SizeFormula::made(&walks, 120, false).unwrap();
    let walk = &walks.days()[7];
    let mut logs = walk.logs().to_vec();
    let of = |logs: &[f64]| {
        formula.size(&Stand {
            logs,
            ..stand(walk, 45, None)
        })
    };
    let before = of(&logs);
    logs[0] -= 0.05;
    assert_eq!(of(&logs).to_bits(), before.to_bits());
    logs[1] -= 0.05;
    assert!(of(&logs) > before);
}

fn formula(first: Asked, second: Asked) -> SizeFormula {
    SizeFormula {
        usual: Usual((0..=375).map(f64::from).collect()),
        numbers: std::array::from_fn(|at| match at < ASKED {
            true => first[at],
            false => second[at - ASKED],
        }),
        held: [(-1.0, 2.0); ASKED],
        knows_lately: true,
    }
}

#[test]
fn a_number_lies_on_its_line_and_stays_level_before_the_first_start_and_after_the_last() {
    let only = |number: usize, value: f64| {
        std::array::from_fn(|at| if at == number { value } else { 0.0 })
    };
    let flat = formula(only(ONE, 0.3), only(ONE, 0.0));
    let sloped = formula(only(ONE, 0.3), only(ONE, 0.6));
    let logs = vec![1.0; 376];
    let at = |formula: &SizeFormula, at: usize| {
        let stand = Stand {
            logs: &logs,
            at,
            vix: 1.0,
            lately: None,
        };
        formula.size(&stand).ln()
    };
    for minute in [5, 30, 200, 330, 370] {
        assert!((at(&flat, minute) - 0.3).abs() < 1e-12);
    }
    assert!((at(&sloped, 200) - 0.3).abs() < 1e-12);
    assert!((at(&sloped, 275) - 0.6).abs() < 1e-12);
    assert_eq!(at(&sloped, 5).to_bits(), at(&sloped, 30).to_bits());
    assert_eq!(at(&sloped, 370).to_bits(), at(&sloped, 330).to_bits());
}

#[test]
fn what_comes_in_is_held_in_the_range_it_was_made_from_and_no_size_runs_away() {
    let mut numbers = [0.0; ASKED];
    (numbers[LAST_HOUR], numbers[SO_FAR]) = (0.9, 0.7);
    let formula = formula(numbers, [0.0; ASKED]);
    let size = |by: f64| {
        let logs: Vec<f64> = (0..=375).map(|at| by * f64::from(at % 2)).collect();
        let stand = Stand {
            logs: &logs,
            at: 200,
            vix: 1.0,
            lately: None,
        };
        formula.size(&stand).ln()
    };
    let one = |by: f64| half_log(by * by);
    assert!((size(1.5) - REMEMBERS_AT_MOST * one(1.5)).abs() < 1e-9);
    assert!((size(1e6) - REMEMBERS_AT_MOST * 2.0).abs() < 1e-9);
    assert!((size(1e-6) + REMEMBERS_AT_MOST).abs() < 1e-9);
}

#[test]
fn too_few_days_make_no_formula_and_days_without_a_week_before_them_do_not_count() {
    let alike = |day: f64, _: &[f64], _: f64| day;
    assert!(SizeFormula::made(&walks_of(99, 7, alike), 120, false).is_none());
    assert!(SizeFormula::made(&walks_of(100, 7, alike), 120, false).is_some());
    assert!(SizeFormula::made(&walks_of(104, 7, alike), 120, true).is_none());
    let made = SizeFormula::made(&walks_of(105, 7, alike), 120, true).unwrap();
    assert!(made.numbers[YESTERDAY] != 0.0 && made.numbers[WEEK] != 0.0);
    let without = SizeFormula::made(&walks_of(105, 7, alike), 120, false).unwrap();
    let walks = walks_of(105, 7, alike);
    let lately = without.usual().lately(walks.week_before(50).unwrap());
    let walk = &walks.days()[50];
    let size = |lately| without.size(&stand(walk, 100, lately));
    assert_eq!(size(lately).to_bits(), size(None).to_bits());
}

#[test]
fn newer_days_weigh_more_and_half_after_125_days() {
    let walks = walks_of(126, 8, |_, _, _| 1.0);
    let weights: Vec<f64> = remembered(walks.days())
        .map(|(_, weight, _)| weight)
        .collect();
    assert_eq!(weights[125], 1.0);
    assert!((weights[0] - 0.5).abs() < 1e-12);
    let grew = |day: usize| if day < 200 { 0.5 } else { 2.0 };
    let dates = dates(400);
    let trading = trading(&dates);
    let (mut bell, mut walks) = (Bell::new(9), Walks::default());
    for (at, date) in dates.iter().enumerate() {
        walks.add(walked(*date, 14.0, &mut bell, |_| grew(at)), &trading);
    }
    let usual = Usual::of(walks.days()).between(0, 375) / (374.0 * A_MINUTE * A_MINUTE);
    let plain = (0.25 + 4.0) / 2.0;
    assert!(usual > 1.3 * plain && usual < 4.0, "{usual}");
}

#[test]
fn nothing_is_learnt_from_a_day_on_which_trading_stood_still() {
    let (learnt, trading) = (walks_of(130, 5, |day, _, _| day), trading(&dates(130)));
    let made = |wild: f64, still: bool| {
        let mut walks = Walks::default();
        for (place, walk) in learnt.days().iter().enumerate() {
            let mut logs = walk.logs().to_vec();
            if place == 60 {
                let start = logs[0];
                let scaled = |log: &mut f64| *log = start + wild * (*log - start);
                logs.iter_mut().for_each(scaled);
                let level = logs[100];
                logs[100..if still { 130 } else { 100 }].fill(level);
            }
            let spot: Vec<Option<f64>> = logs.iter().map(|log| Some(log.exp())).collect();
            let vix = vec![walk.vix(200).map(|vix| 100.0 * vix); spot.len()];
            walks.add(Walk::of(walk.date, &spot, &vix, vix[0]), &trading);
        }
        SizeFormula::made(&walks, 120, false).unwrap()
    };
    assert_eq!(made(1.0, true), made(3.0, true));
    assert_ne!(made(1.0, false), made(3.0, false));
}
