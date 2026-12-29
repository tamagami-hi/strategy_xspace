use super::*;
use crate::whatif::behind::tests::World;
use crate::whatif::judging::WHOLE;
use crate::whatif::judging::tests::asked;
use crate::whatif::paths::over_night::tests::{TODAY, a_market};
use crate::whatif::price::tests::Play;

pub(crate) const DICE: Dice = Dice {
    seed: 1,
    paths: 200,
    least_past_days: 1,
};
const QUIET: f64 = 0.001;

pub(crate) fn played(world: World) -> Option<Result<NightSeen, &'static str>> {
    let mut found = {
        let today = &world.days[TODAY];
        let play = Play {
            today: crate::whatif::behind::tests::MadeDay {
                logs: today.logs.clone(),
                heights: today.heights.clone(),
                unread: Vec::new(),
                untold: Vec::new(),
                ..*today
            },
            world,
        };
        asked((&play, &play.today), WHOLE, &[30], |start| {
            night_seen(start, DICE)
        })
    };
    found.remove(0).found.unwrap()
}

fn a_quiet_night(at: usize, _: &[f64]) -> f64 {
    QUIET * [1.0, -1.0][at % 2]
}

#[test]
fn a_night_is_held_against_the_paths_of_each_form_and_each_draw() {
    let seen = played(a_market(a_quiet_night)).unwrap().unwrap();
    assert_eq!((seen.days_left, seen.kind), (1, NightKind::Ordinary));
    assert_eq!(
        (seen.lent_by, seen.seen.len()),
        (NightKind::Ordinary, SEEDS.len())
    );
    assert!(seen.past_nights > 90, "{}", seen.past_nights);
    for form in seen.seen.iter().flatten() {
        assert_eq!(form.night.of, DICE.paths);
        assert!(
            form.ends
                .iter()
                .all(|end| end.of == DICE.paths && end.under > 0)
        );
        assert!(form.misses.iter().all(|miss| *miss > 0.0));
    }
    let [plain, other] = [0, 1].map(|seed| &seen.seen[seed][0]);
    assert_ne!(plain.misses, other.misses);
    assert!(seen.rivals.iter().flatten().all(|miss| *miss > 0.0));
    assert!(seen.largest.unwrap() > 0.0 && seen.vix_off.is_some());
}

#[test]
fn a_night_wider_than_all_before_it_lies_outside_every_path_and_is_named_so() {
    let wide = |at: usize, before: &[f64]| match at == TODAY + 1 {
        true => 0.05,
        false => a_quiet_night(at, before),
    };
    let seen = played(a_market(wide)).unwrap().unwrap();
    assert!(seen.real.abs() > seen.largest.unwrap());
    for form in seen.seen.iter().flatten() {
        assert_eq!(form.night.under, form.night.of);
        assert_eq!(form.ends[0].under, form.ends[0].of);
    }
}

#[test]
fn a_night_whose_next_day_is_not_held_is_left_out_by_name() {
    let mut world = a_market(a_quiet_night);
    world.days.pop();
    assert_eq!(played(world), Some(Err("next_day_not_held")));
    let mut world = a_market(a_quiet_night);
    world.days[TODAY + 1].untold = vec![OPENS];
    assert_eq!(played(world), Some(Err("a_minute_is_missing")));
}

#[test]
fn on_an_expiry_day_no_night_is_asked() {
    let mut world = a_market(a_quiet_night);
    world.days[TODAY].day.expiry = world.days[TODAY].day.date;
    world.days[TODAY].day.days_left = 0;
    assert_eq!(played(world), None);
}
