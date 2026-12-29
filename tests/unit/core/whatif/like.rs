use super::*;
use crate::whatif::behind::tests::{World, left, made_day};
use crate::whatif::behind::{Form, runs};
use crate::whatif::judging::LIKE;
use crate::whatif::made::weekdays;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const FROM: usize = 60;

pub(crate) fn a_market_that_wakes(at: usize) -> World {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let mut bell = Bell::new(77);
    let days = (0..130).map(|place| {
        let days_left = [3, 1][place % 2];
        let day = left(dates[place], dates[place + days_left], days_left);
        let mut made = made_day(day, &mut bell, (1.0, 0.0, 0.1));
        let lively = (0.5 * bell.drawn()).exp();
        let stood = made.logs[at];
        for log in &mut made.logs[at..] {
            *log = stood + lively * (*log - stood);
        }
        made
    });
    World::of(&dates, days.collect())
}

fn on(world: &World, form: Form) -> Behind {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    world.behind(left(dates[140], dates[141], 1), form)
}

fn like_at(behind: &Behind, from: usize, at: usize) -> Option<(Like, Vec<Option<Lent>>)> {
    let rule = crate::whatif::behind::tests::RULE;
    let run = Run { from: at, to: 360 };
    let lenders = behind.lenders(run);
    let lent = lenders
        .iter()
        .map(|then| behind.lent(then, run, from, &rule));
    let lent: Vec<Option<Lent>> = lent.collect();
    Like::at_a_join(behind, (from, run), lenders, &lent).map(|like| (like, lent))
}

#[test]
fn a_past_day_is_most_like_itself_however_much_larger_all_of_it_is() {
    let world = a_market_that_wakes(FROM);
    let behind = on(&world, LIKE);
    let (like, lent) = like_at(&behind, FROM, 120).unwrap();
    let run = Run { from: 120, to: 360 };
    for day in [3, 40, 129] {
        let walk = behind.walk(&behind.lenders(run)[day]);
        let size = lent[day].as_ref().unwrap().size;
        let twice: Vec<f64> = walk.logs().iter().map(|log| 2.0 * log).collect();
        for (logs, size) in [(walk.logs(), size), (&twice, 2.0 * size)] {
            let so_far = like.so_far(&behind, &logs[..=120], size);
            let apart: Vec<f64> = (0..130).map(|other| like.apart(&so_far, other)).collect();
            assert!(apart[day] < 1e-12, "{day}: {}", apart[day]);
            let near = apart.iter().filter(|apart| **apart < 1.0).count();
            assert!((1..60).contains(&near), "{day}: {near}");
        }
    }
}

#[test]
fn the_last_hour_and_the_minutes_since_the_start_are_read_and_nothing_after_the_join() {
    let mut world = a_market_that_wakes(FROM);
    let behind = on(&world, LIKE);
    let (like, lent) = like_at(&behind, FROM, 180).unwrap();
    assert_eq!((like.from, like.since, like.at), (60, 120, 180));
    let size = lent[8].as_ref().unwrap().size;
    let so_far = |world: &World| like.so_far(&behind, &world.days[8].logs, size);
    let before = so_far(&world);
    let day = &mut world.days[8];
    let stood = day.logs[180];
    day.logs[181..]
        .iter_mut()
        .for_each(|log| *log = 3.0 * (*log - stood) + stood);
    let after = so_far(&world);
    assert!(before.iter().zip(after).all(|(a, b)| (a - b).abs() < 1e-9));
    let day = &mut world.days[8];
    for at in 121..=180 {
        day.logs[at] = day.logs[120];
    }
    day.logs[150] += 1e-9;
    let still = so_far(&world);
    assert!(
        still[0] < before[0] - 1.0 && still[1] < before[1],
        "{still:?}"
    );
    assert!(still[2].abs() < 1e-3, "{still:?}");
}

#[test]
fn a_form_that_looks_for_none_and_a_picture_s_first_run_have_no_like_day() {
    let world = a_market_that_wakes(FROM);
    let behind = on(&world, LIKE);
    assert!(like_at(&behind, 120, 120).is_none());
    let form = Form {
        like: false,
        ..LIKE
    };
    assert!(like_at(&on(&world, form), FROM, 120).is_none());
}

#[test]
fn after_few_minutes_a_day_counts_as_like_more_easily() {
    let world = a_market_that_wakes(FROM);
    let behind = on(&world, LIKE);
    let widths = |from: usize| like_at(&behind, from, 120).unwrap().0.widths;
    assert_eq!(widths(90), WIDTHS);
    assert_eq!(widths(30), WIDTHS);
    let (few, one) = (widths(90 + 15), widths(119));
    for of in 0..READ {
        assert!((few[of] / WIDTHS[of] - 2.0_f64.sqrt()).abs() < 1e-12);
        assert!((one[of] / WIDTHS[of] - 30.0_f64.sqrt()).abs() < 1e-12);
    }
}

#[test]
fn a_past_day_with_a_minute_missing_before_the_join_is_never_like() {
    let mut world = a_market_that_wakes(FROM);
    world.days[8].untold = vec![100];
    let behind = on(&world, LIKE);
    let (like, _) = like_at(&behind, FROM, 120).unwrap();
    assert_eq!(like.apart(&[0.0; READ], 8), f64::INFINITY);
    assert!(like.apart(&[0.0; READ], 9).is_finite());
    assert_eq!(runs(FROM, 375, 120).len(), 4);
}
