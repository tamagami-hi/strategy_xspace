use super::*;
use crate::whatif::luck::Stands;
use time::Date;

const DAYS: usize = 600;

fn stands(share: f64) -> Stands {
    Stands {
        under: (share * 2_000.0) as usize,
        alike: 0,
        of: 2_000,
    }
}

pub(crate) fn day(at: usize, misses: [f64; FORMS], share: impl Fn(usize, f64) -> f64) -> NightSeen {
    let even = ((at * 7 % DAYS) as f64 + 0.5) / DAYS as f64;
    let of = |form: usize| FormSeen {
        night: stands(share(form, even)),
        ends: [stands(share(form, even)); ENDS.len()],
        misses: [misses[form]; ENDS.len()],
    };
    let kind = NightKind::ALL[usize::from(at % 5 == 4 && at.is_multiple_of(2))];
    NightSeen {
        date: Date::from_ordinal_date(2020 + (at % 5) as i32, 40).unwrap(),
        days_left: 1,
        kind,
        lent_by: kind,
        past_nights: 900,
        real: if at.is_multiple_of(3) { -0.02 } else { 0.01 },
        largest: Some(0.015),
        vix_off: Some(if at.is_multiple_of(2) { 0.02 } else { -0.04 }),
        rivals: [[0.6, 0.7]; ENDS.len()],
        seen: vec![std::array::from_fn(of); SEEDS.len()],
        heights: Err("not_asked"),
    }
}

fn days(misses: [f64; FORMS], share: impl Fn(usize, f64) -> f64 + Copy) -> Vec<NightSeen> {
    (0..DAYS).map(|at| day(at, misses, share)).collect()
}

fn form_of(seen: &[NightSeen]) -> Option<usize> {
    chosen(&seen.iter().collect::<Vec<_>>())
}

#[test]
fn the_simplest_form_that_holds_is_taken_unless_another_misses_less_in_every_draw() {
    let right = |_: usize, even: f64| even;
    assert_eq!(form_of(&days([0.5, 0.5, 0.5], right)), Some(0));
    let mut better = days([0.5, 0.49, 0.5], right);
    assert_eq!(form_of(&better), Some(1));
    for day in &mut better {
        day.seen[3][1].misses = [0.51; ENDS.len()];
    }
    assert_eq!(form_of(&better), Some(0));
    assert_eq!(form_of(&days([0.5, 0.49, 0.48], right)), Some(2));
}

#[test]
fn a_form_too_narrow_at_its_edges_or_over_the_night_does_not_come_into_question() {
    let narrow = |form: usize, even: f64| match form {
        0 => (1.3 * (even - 0.5) + 0.5).clamp(0.0, 1.0),
        _ => even,
    };
    assert_eq!(form_of(&days([0.4, 0.5, 0.5], narrow)), Some(1));
    let all = |_: usize, even: f64| narrow(0, even);
    assert_eq!(form_of(&days([0.4, 0.5, 0.5], all)), None);
    assert_eq!(form_of(&[]), None);
}

#[test]
fn the_report_tells_the_choice_on_the_first_years_and_the_kinds_of_night() {
    let seen = days([0.5, 0.49, 0.5], |_, even| even);
    let told = nights_json(&seen);
    assert_eq!(told["chosen"], json!("night_like"));
    let first = &told["tried_on_2020_to_2022"]["night_plain"];
    assert_eq!(first["comes_into_question"], json!(true));
    assert_eq!(first["chosen_on"]["days"], json!(DAYS / 5 * 3));
    assert_eq!(told["chosen_on_all_days"]["days"], json!(DAYS));
    assert_eq!(
        told["chosen_on_the_later_years"]["days"],
        json!(DAYS / 5 * 2)
    );
    let misses = &told["misses_on_all_days"]["close"];
    assert_eq!(misses["night_like"].as_array().unwrap().len(), SEEDS.len());
    let near = |of: &Value, by_hand: f64| (of.as_f64().unwrap() - by_hand).abs() < 1e-9;
    assert!(near(&misses["past_days_unscaled"], 0.7));
    let kinds = &told["kinds_of_night"];
    let [ordinary, weekend] = ["ordinary", "weekend"].map(|kind| &kinds[kind]);
    assert_eq!(weekend["nights"], json!(DAYS / 10));
    assert_eq!(weekend["lent_by_the_weekends"], json!(0));
    assert_eq!(ordinary["nights"], json!(DAYS - DAYS / 10));
    assert!(near(&ordinary["falls"]["size"], 0.02) && near(&ordinary["rises"]["size"], 0.01));
    let beyond = [ordinary, weekend].map(|kind| kind["real_beyond_the_largest"].as_u64().unwrap());
    assert_eq!(beyond.iter().sum::<u64>(), DAYS as u64 / 3);
    let vix = &told["india_vix_kept_against_the_real_one_at_09_30"];
    assert!(near(&vix["lean"], -0.01) && near(&vix["90_of_100_within"], 0.04));
    let nothing = nights_json(&[]);
    assert_eq!(
        (&nothing["chosen"], &nothing["chosen_on_all_days"]),
        (&json!(null), &json!(null))
    );
}
