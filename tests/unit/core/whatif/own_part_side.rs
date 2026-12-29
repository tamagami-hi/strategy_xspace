use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::fades::TILT;
use crate::whatif::judging::WHOLE;
use crate::whatif::judging::tests::asked;
use crate::whatif::own_part::{own_part_json, own_part_seen};
use crate::whatif::price::tests::{Play, play};

const FROM: usize = 30;
const HOUR: usize = 60;
const LEANS: f64 = 0.4;
const LEANT: f64 = LEANS * HOUR as f64 / 375.0;

fn whose_tilt_goes_with_the_index() -> Play {
    let mut play = play(1);
    for day in &mut play.world.days {
        day.leans = LEANS * (day.logs[FROM + HOUR] - day.logs[FROM]).signum();
    }
    play
}

fn seen(play: &Play, form: Form) -> (AtAnEnd, Value) {
    let found = asked((play, &play.today), form, &[FROM], |start| {
        own_part_seen(start, |_| Some(RULE)).unwrap()
    });
    let seen = found.into_iter().next().unwrap().found.unwrap();
    let told = own_part_json(std::slice::from_ref(&seen));
    let hour = &told["groups"]["1_day_left"]["all_years"]["60_minutes"];
    (seen.ends[0].clone().unwrap(), hour[THEIR_SIDE].clone())
}

#[test]
fn only_paths_that_stand_on_the_day_s_side_are_held_beside_it() {
    let spot = [vec![100.0; 5], vec![101.0, 99.0, f32::NAN, 100.0, 102.0]].concat();
    let paths = Paths::of(FROM, 5, [spot, Vec::new(), Vec::new()]);
    assert_eq!(on_the_side(&paths, 1, 7.0), [0, 4]);
    assert_eq!(on_the_side(&paths, 1, -7.0), [1]);
    assert_eq!(on_the_side(&paths, 1, 0.0), [0; 0]);
}

#[test]
fn a_tilt_that_goes_with_the_index_does_so_on_the_paths_only_where_one_day_lends_both() {
    let play = whose_tilt_goes_with_the_index();
    let (end, told) = seen(&play, REMEMBERS);
    let theirs = LEANT * end.went.signum();
    let [every, side] = [end.small[TILT], end.on_the_side.small[TILT]].map(Option::unwrap);
    assert_eq!(side.real, every.real);
    assert!(
        every.at[0] < -LEANT / 2.0 && every.at[4] > LEANT / 2.0,
        "{every:?}"
    );
    for at in side.at {
        assert!(
            (at - theirs).abs() < LEANT / 4.0,
            "{side:?} beside {theirs}"
        );
    }
    assert_eq!(told[SMALL_MOVES[TILT]]["days"], 1);
    assert!(told["paths_two_places_above"]["days"].is_u64(), "{told}");
    let (end, _) = seen(&play, WHOLE);
    let side = end.on_the_side.small[TILT].unwrap();
    assert!(
        side.at[0] < -LEANT / 2.0 && side.at[4] > LEANT / 2.0,
        "{side:?}"
    );
}
