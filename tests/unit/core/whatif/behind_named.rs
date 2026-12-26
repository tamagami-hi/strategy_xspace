use super::tests::{REMEMBERS, VIX, height_at, made_day, with_one};
use super::*;
use crate::whatif::made::weekdays;
use crate::whatif::walk::tests::{A_MINUTE, Bell};
use time::macros::date;

pub(crate) fn moves_of(slots: f64) -> f64 {
    let (slot, night) = (0.0008_f64.powi(2), 0.0035_f64.powi(2));
    (slots * slot / (75.0 * slot + night)).sqrt()
}

#[test]
fn a_past_day_s_options_priced_what_was_left_of_that_day_and_not_of_their_life() {
    let close = |found: Option<(f64, f64)>, height: f64, slots: f64| {
        let (priced, expected) = found.unwrap();
        let by_hand = height * moves_of(slots);
        assert!((priced / by_hand - 1.0).abs() < 1e-5, "{priced} {by_hand}");
        assert!(expected > 0.0);
    };
    let of = |behind: &Behind, at: usize| {
        let [then] = behind.alike() else {
            panic!("one day is alike");
        };
        behind.priced_and_expected(then, at)
    };
    for days_left in [0, 1] {
        let (mut world, behind) = with_one(days_left, |_| {});
        close(of(&behind, 130), height_at(130, 0.2), 49.0);
        close(of(&behind, 345), height_at(345, 0.2), 6.0);
        assert_eq!(of(&behind, 350).is_some(), days_left == 1);
        assert_eq!(of(&behind, 375), None);
        assert!((behind.between(130, 345) - moves_of(43.0).powi(2)).abs() < 1e-12);
        let date = world.days[70].day.date;
        let earlier = world.sessions.clone().into_iter();
        let earlier = earlier.map(|row| crate::tables::SessionRow {
            close: time::macros::time!(15:15),
            on_date: Some(date),
            ..row
        });
        world.sessions.extend(earlier);
        let behind = world.behind(behind.day(), REMEMBERS);
        close(of(&behind, 130), height_at(130, 0.2), 46.0);
        assert_eq!(of(&behind, 360), None);
    }
}

#[test]
fn the_size_formula_expects_of_the_rest_of_a_day_what_such_days_moved() {
    let (world, behind) = with_one(1, |_| {});
    let mut bell = Bell::new(6);
    let today = made_day(behind.day(), &mut bell, (1.0, 0.0, 0.0));
    for at in [60, 200, 330] {
        let walk = crate::whatif::paths::today(&world.known(&today, at));
        let expected = behind.expected(&walk, VIX / 100.0);
        let usual = VIX / 100.0 * A_MINUTE * ((375 - at) as f64).sqrt();
        assert!((0.8..1.2).contains(&(expected / usual)), "{at}: {expected}");
    }
}

#[test]
fn a_named_day_comes_with_the_trading_day_before_it() {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let (_, behind) = with_one(1, |_| {});
    let of = |date: Date| {
        let (day, before) = behind.named(date)?;
        Some((day.date, before.map(|walk| walk.date)))
    };
    assert_eq!(of(dates[70]), Some((dates[70], Some(dates[69]))));
    assert_eq!(of(dates[0]), Some((dates[0], None)));
    assert_eq!((of(dates[140]), of(dates[141])), (None, None));
}
