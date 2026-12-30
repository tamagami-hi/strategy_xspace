use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, VIX, World, left, made_day};
use crate::whatif::judging::{WHOLE, WITH_A_LIKE_MORNING};
use crate::whatif::made::weekdays;
use crate::whatif::paths::today;
use crate::whatif::walk::tests::Bell;
use time::Date;
use time::macros::date;

const DAYS: usize = 130;
const HALF_AFTER: f64 = 125.0;
const STILL: f64 = 1e-3;

fn dates() -> Vec<Date> {
    weekdays(date!(2022 - 01 - 03), 150)
}

pub(crate) fn a_market_whose_expiry_mornings_are_lively() -> World {
    let (dates, mut bell) = (dates(), Bell::new(41));
    let days = (0..DAYS).map(|place| {
        let days_left = [0, 1, 3, 2][place % 4];
        let day = left(dates[place], dates[place + days_left], days_left);
        let wild = (0.4 * bell.drawn()).exp();
        let mut made = made_day(day, &mut bell, (wild, 0.02 * (place % 5) as f64, 0.1));
        let morning = if days_left == 0 { 2.0 } else { 1.0 };
        let stood = made.logs[..=90].to_vec();
        for at in 1..=375 {
            let step = match at {
                ..=90 => morning * (stood[at] - stood[at - 1]),
                _ => continue,
            };
            made.logs[at] = made.logs[at - 1] + step;
        }
        made.vix = VIX * (0.1 * bell.drawn()).exp();
        made
    });
    World::of(&dates, days.collect())
}

pub(crate) fn today_of(days_left: usize) -> MadeDay {
    let dates = dates();
    let day = left(dates[140], dates[140 + days_left], days_left);
    made_day(day, &mut Bell::new(5), (1.6, 0.05, 0.0))
}

fn like(world: &World, today_is: &MadeDay, at: usize, form: Form) -> Option<Vec<f64>> {
    let known = world.known(today_is, at);
    let behind = world.behind(today_is.day, form);
    let vix = known.india_vix().unwrap() / 100.0;
    behind.like_this_morning(&today(&known), known.evening().index, vix)
}

struct ByHand {
    size: f64,
    way: f64,
}

fn by_hand(world: &World, today_is: &MadeDay, at: usize) -> Vec<f64> {
    let to_paise = |log: f64| ((log.exp() * 100.0).round() / 100.0).ln();
    let logs = |day: &MadeDay| -> Vec<f64> { day.logs.iter().map(|log| to_paise(*log)).collect() };
    let vix_of = |day: &MadeDay| (day.vix * 100.0).round() / 1e4;
    let squares = |logs: &[f64]| -> f64 {
        let moves = logs[1..=at].windows(2);
        moves.map(|two| (two[1] - two[0]).powi(2)).sum()
    };
    let usual = |expires: bool| {
        let (mut sums, mut weights) = (0.0, 0.0);
        for (place, day) in world.days.iter().enumerate() {
            if (day.day.days_left == 0) == expires {
                let weight = 0.5_f64.powf((DAYS - 1 - place) as f64 / HALF_AFTER);
                sums += weight * squares(&logs(day)) / vix_of(day).powi(2);
                weights += weight;
            }
        }
        sums / weights
    };
    let began = |day: &MadeDay, vix: f64, evening: f64| ByHand {
        size: (squares(&logs(day)) / vix.powi(2) / usual(day.day.days_left == 0) + STILL).ln()
            / 2.0,
        way: ((logs(day)[at] - evening) / (vix / 250.0_f64.sqrt())).clamp(-3.0, 3.0),
    };
    let now = began(today_is, today_is.vix / 100.0, 25_000.0_f64.ln());
    let then: Vec<ByHand> = (1..DAYS)
        .map(|place| {
            let (evening, day) = (&world.days[place - 1], &world.days[place]);
            began(day, vix_of(day), logs(evening)[375])
        })
        .collect();
    let width = |of: fn(&ByHand) -> f64| {
        let mean = then.iter().map(of).sum::<f64>() / then.len() as f64;
        let squares = then
            .iter()
            .map(|then| (of(then) - mean).powi(2))
            .sum::<f64>();
        1.5 * (squares / then.len() as f64).sqrt()
    };
    let widths = [width(|then| then.size), width(|then| then.way)];
    let like = then.iter().map(|then| {
        let apart = [now.size - then.size, now.way - then.way];
        let apart = (apart[0] / widths[0]).powi(2) + (apart[1] / widths[1]).powi(2);
        (-apart / 2.0).exp()
    });
    std::iter::once(0.0).chain(like).collect()
}

#[test]
fn a_past_day_counts_by_how_its_morning_was_as_reckoned_by_hand() {
    let world = a_market_whose_expiry_mornings_are_lively();
    for (days_left, at) in [(1, 30), (0, 60), (1, 210)] {
        let today = today_of(days_left);
        let told = like(&world, &today, at, WITH_A_LIKE_MORNING).unwrap();
        let by_hand = by_hand(&world, &today, at);
        assert_eq!(told.len(), DAYS);
        for (place, (told, by_hand)) in told.iter().zip(&by_hand).enumerate() {
            assert!(
                (told - by_hand).abs() < 1e-9,
                "{at} {place}: {told} {by_hand}"
            );
        }
        let near = told.iter().filter(|like| **like > 0.9).count();
        let far = told.iter().filter(|like| **like < 0.3).count();
        assert!(near > 0 && far > 0, "{at}: {near} {far}");
    }
}

#[test]
fn a_form_that_does_not_ask_for_it_gets_no_answer() {
    let world = a_market_whose_expiry_mornings_are_lively();
    assert_eq!(like(&world, &today_of(1), 60, WHOLE), None);
}

#[test]
fn in_the_first_minute_only_the_way_since_the_evening_speaks() {
    let world = a_market_whose_expiry_mornings_are_lively();
    let mut today = today_of(1);
    let read = |today: &MadeDay| like(&world, today, 1, WITH_A_LIKE_MORNING).unwrap();
    let before = read(&today);
    assert!(before[1..].iter().all(|like| *like > 0.0));
    assert!(before[1..].iter().any(|like| *like < 0.8));
    let moved = today.logs[1] + 0.02;
    today.logs[1] = moved;
    assert_ne!(read(&today), before);
}

#[test]
fn a_day_whose_evening_before_is_not_known_has_no_weight() {
    let mut world = a_market_whose_expiry_mornings_are_lively();
    world.days.remove(40);
    let like = like(&world, &today_of(1), 60, WITH_A_LIKE_MORNING).unwrap();
    let without = (0..DAYS - 1).filter(|place| like[*place] == 0.0);
    assert_eq!(without.collect::<Vec<usize>>(), [0, 40]);
}

#[test]
fn no_minute_after_the_start_is_read_on_the_past_day_either() {
    let mut world = a_market_whose_expiry_mornings_are_lively();
    let read = |world: &World, at: usize| like(world, &today_of(1), at, WITH_A_LIKE_MORNING);
    let before = read(&world, 60);
    let last = &mut world.days[DAYS - 1];
    let stood = last.logs[60];
    for log in &mut last.logs[61..] {
        *log = stood + 3.0 * (*log - stood) + 0.01;
    }
    assert_eq!(read(&world, 60), before);
    assert_ne!(read(&world, 61), before);
}

#[test]
fn a_day_that_does_not_reach_the_close_lends_its_morning_and_does_not_widen_the_spread() {
    let mut world = a_market_whose_expiry_mornings_are_lively();
    let before = like(&world, &today_of(1), 60, WITH_A_LIKE_MORNING).unwrap();
    world.days[50].untold = vec![300];
    let after = like(&world, &today_of(1), 60, WITH_A_LIKE_MORNING).unwrap();
    assert!(after[50] > 0.0);
    let same = before.iter().zip(&after);
    assert!(same.clone().all(|(one, other)| (one - other).abs() < 0.02));
    assert!(same.clone().any(|(one, other)| one != other));
}
