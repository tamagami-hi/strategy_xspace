use super::*;
use crate::whatif::behind::tests::{RULE, World, height_at};
use crate::whatif::judging::WHOLE;
use crate::whatif::paths::over_night::Tomorrow;
use crate::whatif::paths::over_night::nights_before;
use crate::whatif::paths::over_night::tests::{TODAY, a_market_from, on};
use crate::whatif::walk::tests::Bell;
use time::Date;
use time::macros::date;

const SINCE: Date = date!(2022 - 08 - 01);
const USUAL: f64 = 0.004;
const PATHS: u32 = 400;
const SEED: u64 = 3;

fn nights_that_fall_and_rise() -> World {
    let mut bell = Bell::new(17);
    let moves: Vec<f64> = (0..200).map(|_| USUAL * bell.drawn()).collect();
    a_market_from(SINCE, 0.0, |at, _| moves[at])
}

pub(crate) fn whose_heights_answer(answer: impl Fn(Date, NightMoved) -> f64) -> World {
    let mut world = nights_that_fall_and_rise();
    let (_, behind, _) = on(&world, WHOLE);
    let all = nights_before(&behind);
    let usual = usual_nights(&all);
    let last = world.days.len() - 1;
    for next in 1..=last {
        if world.days[next].day.days_left > 0 {
            continue;
        }
        let [evening, morning] = [next - 1, next].map(|at| &world.days[at]);
        let by = morning.logs[OPENS] - evening.logs[375];
        let known = all.iter().find(|night| night.next == next);
        let kind = known.map_or(0, |night| night.kind as usize);
        let moved = NightMoved {
            by,
            usual: by / (usual[kind] * evening.vix / PERCENT),
        };
        let times = answer(evening.day.date, moved).exp();
        let heights = world.days[next].heights.iter_mut();
        heights.for_each(|height| *height *= times);
    }
    world
}

fn asked<T>(world: &World, of: impl Fn(&NightSmiles<'_>, &Tomorrow) -> T) -> T {
    let (_, behind, tomorrow) = on(world, WHOLE);
    let all = nights_before(&behind);
    let both = [&behind, &tomorrow.behind];
    let smiles = NightSmiles::of(both, &all, (0.14, 1), &RULE).unwrap();
    of(&smiles, &tomorrow)
}

fn by_way([fall, rise]: [f64; 2]) -> impl Fn(NightMoved) -> f64 {
    move |moved| [fall, rise][usize::from(moved.by >= 0.0)] * moved.usual.abs()
}

const EVENING: Evening = Evening {
    height: 0.0085,
    tilt: -0.07,
    vix: 0.14,
};

fn all_paths(smiles: &NightSmiles<'_>, form: HeightForm, usual: f64) -> Vec<f64> {
    let moved = NightMoved {
        by: usual * USUAL,
        usual,
    };
    let of = |path: u32| smiles.changed(form, (SEED, path), (EVENING, moved));
    (0..PATHS).filter_map(of).collect()
}

fn mean_and_spread(values: &[f64]) -> (f64, f64) {
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let squares = values.iter().map(|value| (value - mean).powi(2));
    (mean, (squares.sum::<f64>() / count).sqrt())
}

#[test]
fn the_night_s_answer_is_made_from_the_years_before_falls_and_rises_apart() {
    let answered = by_way([0.06, -0.04]);
    let this_year = |date: Date| if date.year() == 2023 { 0.5 } else { 0.0 };
    let still = whose_heights_answer(|_, _| 0.0);
    let calm = asked(&still, |smiles, _| smiles.answers.unwrap());
    let world = whose_heights_answer(|date, moved| answered(moved) + this_year(date));
    let [fall, rise] = asked(&world, |smiles, _| smiles.answers.unwrap());
    let (fall, rise) = (fall - calm[0], rise - calm[1]);
    assert!((fall - 0.06).abs() < 1e-3, "{fall}");
    assert!((rise + 0.04).abs() < 1e-3, "{rise}");
}

#[test]
fn a_night_is_lent_with_the_same_time_left_and_a_smile_at_both_ends() {
    let mut world = nights_that_fall_and_rise();
    let nights = asked(&world, |smiles, _| smiles.nights);
    assert_eq!(nights, TODAY / 2);
    world.days[10].unread = vec![375];
    world.days[13].unread = vec![OPENS];
    assert_eq!(asked(&world, |smiles, _| smiles.nights), nights - 2);
}

#[test]
fn what_is_left_over_goes_with_the_night_s_move_only_where_a_like_night_lends_it() {
    let bent = |moved: NightMoved| 0.1 * moved.usual.powi(2).min(9.0);
    let world = whose_heights_answer(|_, moved| bent(moved));
    let still = whose_heights_answer(|_, _| 0.0);
    for usual in [-1.0, 0.2, 1.0] {
        let form = HeightForm::OfALikeNight;
        let calm = asked(&still, |smiles, _| all_paths(smiles, form, usual));
        let [any, like] = [HeightForm::OfTheNight, form].map(|form| {
            let changed = asked(&world, |smiles, _| all_paths(smiles, form, usual));
            mean_and_spread(&changed)
        });
        let (calm, _) = mean_and_spread(&calm);
        let by_hand = 0.1 * usual * usual;
        assert!((like.0 - calm - by_hand).abs() < 0.06, "{usual}: {like:?}");
        assert!(any.1 > 1.2 * like.1, "{usual}: {any:?} and {like:?}");
    }
}

#[test]
fn as_by_day_the_rule_answers_the_move_and_the_night_s_own_numbers_do_not() {
    let world = whose_heights_answer(|_, moved| by_way([0.06, -0.04])(moved));
    let other = whose_heights_answer(|_, moved| by_way([0.09, 0.02])(moved));
    let form = HeightForm::AsByDay;
    let apart = [&world, &other].map(|world| {
        asked(world, |smiles, _| {
            let [fell, rose] = [-1.0, 1.0].map(|usual| all_paths(smiles, form, usual));
            fell.iter()
                .zip(&rose)
                .map(|(fell, rose)| fell - rose)
                .collect::<Vec<f64>>()
        })
    });
    assert!(apart[0].iter().all(|apart| *apart > 0.0));
    for (one, other) in apart[0].iter().zip(&apart[1]) {
        assert!((one - other).abs() < 1e-9);
    }
}

#[test]
fn from_twenty_past_nine_on_the_height_goes_as_a_past_morning_did() {
    let world = nights_that_fall_and_rise();
    let by_hand = height_at(30, 0.1) / height_at(OPENS, 0.1);
    asked(&world, |_, tomorrow| {
        let stood = (EVENING.height, EVENING.tilt);
        let mut read = 0;
        for (smile, then) in (0..).zip(tomorrow.behind.alike()) {
            let logs = tomorrow.behind.walk(then).logs();
            let its_own = (30, logs[30] - logs[OPENS]);
            let Some(later) = tomorrow.morning(smile, stood, its_own) else {
                continue;
            };
            let ratio = later / EVENING.height;
            assert!(
                (ratio / by_hand - 1.0).abs() < 0.01,
                "{ratio} for {by_hand}"
            );
            read += 1;
        }
        assert!(read > 20, "{read}");
        let nowhere = tomorrow.morning(0, stood, (OPENS, 0.0));
        assert_eq!(nowhere, None);
    });
}
