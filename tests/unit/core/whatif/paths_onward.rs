use super::tests::{Drawn, drawn};
use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{REMEMBERS, RULE, left, made_day};
use time::macros::date;

const WANTED: [usize; 3] = [150, 3, 41];
const SHORT: Form = Form {
    one_size: true,
    ..Form::plain(60)
};

fn many() -> Drawn {
    drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        let wild = [0.6, 1.0, 1.7][at % 3];
        (at % 2 == 1).then(|| made_day(day, bell, (wild, 0.0, 0.1)))
    })
}

fn from(made: &Drawn, (at, form): (usize, Form), kept: &Paths) -> Result<Paths, NotKnown> {
    let behind = made.world.behind(made.today.day, form);
    let known = made.world.known(&made.today, at);
    onward(&known, &behind, &RULE, (kept, &WANTED, 1))
}

#[test]
fn from_the_minute_they_were_drawn_at_the_chosen_paths_come_back_to_the_last_bit() {
    let made = many();
    for form in [REMEMBERS, SHORT] {
        let kept = made.paths(45, form);
        let again = from(&made, (45, form), &kept).unwrap();
        let same = kept.only(&WANTED);
        assert_eq!((&again.runs, again.halted), (&same.runs, 0));
        for minute in 0..same.minutes() {
            let of = |paths: &Paths| {
                let columns = [Paths::spot, Paths::height, Paths::grown];
                let columns = columns.map(|of| of(paths, minute).to_vec());
                (columns, [0, 1, 2].map(|path| paths.small(path, minute)))
            };
            assert_eq!(of(&again), of(&same), "{minute}");
        }
    }
}

#[test]
fn later_they_start_from_the_present_and_follow_the_same_past_days_run_by_run() {
    let made = many();
    let kept = made.paths(45, SHORT);
    for at in [61, 119, 120, 300] {
        let fresh = made.paths(at, SHORT);
        let found = from(&made, (at, SHORT), &kept).unwrap();
        assert_eq!((found.count, found.from), (3, at));
        let starts = |paths: &Paths| {
            let of = [paths.spot(0), paths.height(0), paths.grown(0)];
            of.map(|values| values[0])
        };
        assert_eq!(starts(&found), starts(&fresh));
        assert!(found.spot(0).iter().all(|spot| *spot == fresh.spot(0)[0]));
        let passed = kept.runs.len() - found.runs.len();
        assert_eq!(passed, at / 60);
        for (run, then) in found.runs.iter().zip(&kept.runs[passed..]) {
            assert_eq!(run.run.to, then.run.to);
            assert_eq!(run.taken, WANTED.map(|path| then.taken[path]));
        }
    }
}

#[test]
fn a_past_day_that_cannot_lend_any_more_ends_its_path_and_no_other() {
    let mut made = many();
    let kept = made.paths(45, SHORT);
    let place = kept.runs[2].taken[WANTED[1]];
    let behind = made.world.behind(made.today.day, SHORT);
    let day = behind.walk(&behind.alike()[place as usize]).date;
    let held = made.world.days.iter_mut().find(|held| held.day.date == day);
    held.unwrap().untold = vec![170];
    let found = from(&made, (100, SHORT), &kept).unwrap();
    let ended: Vec<bool> = found.spot(80).iter().map(|spot| spot.is_nan()).collect();
    let same = |path: usize| kept.runs[2].taken[path] == place;
    assert_eq!(ended, WANTED.map(same));
    assert!(found.spot(20).iter().all(|spot| spot.is_finite()));
}

#[test]
fn what_is_kept_to_rank_holds_the_index_and_the_past_days_and_the_rest_is_made_from_them() {
    let made = many();
    let kept = made.paths(45, SHORT);
    let light = kept.to_rank();
    assert_eq!(
        (light.spots().path(41), &light.runs),
        (kept.spots().path(41), &kept.runs)
    );
    assert!(light.height.is_empty() && light.grown.is_empty());
    assert_eq!(light.fades, Fades::default());
    let on = |kept: &Paths| from(&made, (119, SHORT), kept).unwrap();
    assert_eq!(on(&light), on(&kept));
}
