use super::*;
use crate::whatif::night_heights::HeightStands;
use crate::whatif::nights_report::tests::day as a_night;

const DAYS: usize = 600;
const PATHS: usize = 1_000;

fn stands(share: f64) -> Stands {
    Stands {
        under: (share.clamp(0.0, 1.0) * PATHS as f64) as usize,
        alike: 0,
        of: PATHS,
    }
}

fn seen(misses: [f64; HEIGHT_FORMS], share: impl Fn(usize, Way, f64) -> f64) -> Vec<NightSeen> {
    let of = |at: usize| {
        let even = ((at * 7 % DAYS) as f64 + 0.5) / DAYS as f64;
        let way = Way::ALL[at / 5 % 2];
        let form = |form: usize| HeightStands {
            stands: [stands(share(form, way, even)); 2],
            miss: misses[form],
        };
        let heights = HeightSeen {
            ways: [way; 2],
            changed: [0.01; 2],
            answers: Some([0.02, -0.01]),
            lenders: 300,
            seen: vec![std::array::from_fn(|at| Some(form(at))); SEEDS.len()],
        };
        NightSeen {
            days_left: 1 + at % 2,
            heights: Ok(heights),
            ..a_night(at, [0.5; 3], |_, even| even)
        }
    };
    (0..DAYS).map(of).collect()
}

fn told(seen: &[NightSeen]) -> Value {
    night_heights_json(seen)
}

const NONE_BETTER: [f64; HEIGHT_FORMS] = [0.03; HEIGHT_FORMS];

#[test]
fn a_right_form_holds_all_sixteen_marks_and_the_simplest_is_taken() {
    let told = told(&seen(NONE_BETTER, |_, _, even| even));
    assert_eq!(told["chosen"], json!("height_as_by_day"));
    let all = &told["chosen_on_all_days"];
    assert_eq!((&all["days"], &all["failed"]), (&json!(DAYS), &json!(0)));
    assert_eq!(all["marks"].as_array().unwrap().len(), 16);
    let first = &told["tried_on_2020_to_2022"]["height_of_the_night"];
    assert_eq!(first["chosen_on"]["days"], json!(DAYS / 5 * 3));
    let mornings = &told["mornings_of_an_expiry_day_judging_nothing"];
    assert_eq!(mornings["days"], json!(DAYS / 2));
    let answers = &told["answers_of_the_night_least_mean_most"]["2021"]["falls"];
    assert_eq!(answers[0], json!(0.02));
}

#[test]
fn another_form_is_taken_only_if_it_misses_less_in_every_draw() {
    let right = |_: usize, _: Way, even: f64| even;
    let mut better = seen([0.03, 0.03, 0.02], right);
    assert_eq!(told(&better)["chosen"], json!("height_of_a_like_night"));
    for night in &mut better {
        let heights = night.heights.as_mut().unwrap();
        heights.seen[4][2].as_mut().unwrap().miss = 0.04;
    }
    assert_eq!(told(&better)["chosen"], json!("height_as_by_day"));
}

#[test]
fn too_narrow_or_leaning_one_way_for_falls_and_the_other_for_rises_does_not_hold() {
    let narrow = |form: usize, _: Way, even: f64| match form {
        0 => 1.25 * (even - 0.5) + 0.5,
        _ => even,
    };
    assert_eq!(
        told(&seen(NONE_BETTER, narrow))["chosen"],
        json!("height_of_the_night")
    );
    let leaning = |_: usize, way: Way, even: f64| match way {
        Way::Fall => even - 0.45 * even * (1.0 - even),
        Way::Rise => even + 0.45 * even * (1.0 - even),
    };
    let told = told(&seen(NONE_BETTER, leaning));
    assert_eq!(told["chosen"], json!(null));
    let marks = &told["tried_on_2020_to_2022"]["height_as_by_day"]["chosen_on"]["marks"];
    let failed = |mark: &&Value| mark["passes"] == json!(false);
    let failed: Vec<&Value> = marks.as_array().unwrap().iter().filter(failed).collect();
    assert!(
        failed.iter().all(|mark| mark["group"] != json!(BOTH_WAYS)),
        "{failed:?}"
    );
    let ranks = failed.iter().filter(|mark| mark["mark"] == json!(RANK));
    assert_eq!(ranks.count(), 4);
}

#[test]
fn a_mean_rank_by_hand_and_a_night_left_out_by_name() {
    let band = rank_by_luck(300, 0.999);
    assert!((band[1] - 0.5 - 3.2905 / 60.0).abs() < 1e-4, "{band:?}");
    let tied = Stands {
        under: 200,
        alike: 100,
        of: 1_000,
    };
    assert_eq!(rank(&tied), 0.25);
    let mut seen = seen(NONE_BETTER, |_, _, even| even);
    seen[0].heights = Err("no_smile_in_the_evening");
    seen[1].heights = Err(FEW_NIGHTS);
    seen[2].heights.as_mut().unwrap().lenders = 120;
    let told = told(&seen);
    let left_out = &told["left_out"]["no_smile_in_the_evening"];
    assert_eq!(left_out, &json!([seen[0].date.to_string()]));
    assert_eq!(told["chosen_on_all_days"]["days"], json!(DAYS - 2));
    let lenders = json!({
        "middle": 300,
        "least": 120,
        "nights_of_2020_to_2022": DAYS / 5 * 3,
        "of_these_left_out_for_few": 1,
    });
    assert_eq!(told["past_nights_to_draw_from"], lenders);
}
