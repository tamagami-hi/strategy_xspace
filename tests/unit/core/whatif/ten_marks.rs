use super::*;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::ten::Worth;
use time::Date;

fn day(at: usize, read_at: usize, [first, nearest, by_chance]: [f64; 3]) -> TenSeen {
    let year = [2021, 2022, 2023, 2025][at % 4];
    TenSeen {
        date: Date::from_ordinal_date(year, (at / 4 % 360 + 1) as u16).unwrap(),
        days_left: at % 5,
        third: Some(at % 3),
        read_at,
        first: [first, 0.996 * first, 0.997 * first],
        first_as_drawn: [first; Form::ALL.len()],
        as_they_stand: [first; Form::ALL.len()],
        nearest,
        nearest_as_drawn: nearest,
        by_chance,
        weighed: [first; Form::ALL.len()],
        worth: Default::default(),
    }
}

fn days(less: [f64; 2]) -> Vec<TenSeen> {
    let mut dice = SplitMix64::new(8);
    let mut noise = || (dice.below(1_001) as f64 / 1_000.0 - 0.5) * 0.2;
    let each = (0..800).map(|at| {
        let [nearest, chance] = less.map(|less| 1.0 / (1.0 - less) + noise());
        day(at, JUDGED_AT, [1.0, nearest, chance])
    });
    each.collect()
}

#[test]
fn forms_that_miss_alike_leave_the_simplest() {
    assert_eq!(simplest([1.0, 0.996, 0.999]), 0);
    assert_eq!(simplest([1.0, 0.99, 0.986]), 1);
    assert_eq!(simplest([1.0, 0.99, 0.98]), 2);
}

#[test]
fn the_word_likely_may_stand_only_if_both_rivals_miss_two_in_a_hundred_more() {
    let both = contest(&days([0.04, 0.05])).unwrap();
    assert_eq!(
        (both.form, both.chosen_on, both.judged_on),
        (Form::Place, 400, 400)
    );
    assert!(both.passes() && (both.nearest.less_by - 0.04).abs() < 0.01);
    let one = contest(&days([0.04, 0.01])).unwrap();
    assert!(one.nearest.passes && !one.by_chance.passes && !one.passes());
    assert!(!contest(&days([0.0, 0.05])).unwrap().passes());
    let report = ten_json(&days([0.04, 0.05]));
    assert_eq!(report["judged"]["word"], json!("likely"));
    let report = ten_json(&days([0.04, 0.01]));
    assert_eq!(report["judged"]["word"], json!("closest_so_far"));
}

#[test]
fn other_readings_are_shown_and_judge_nothing_and_a_score_s_worth_is_added_up() {
    let mut held = days([0.04, 0.05]);
    held.push(day(2, 90, [9.0, 1.0, 1.0]));
    held[0].worth[0][5] = Worth {
        paths: 3,
        away: [(6.0, 3), (0.0, 0), (9.0, 3)],
    };
    held[1].worth[0][5] = Worth {
        paths: 1,
        away: [(2.0, 1), (1.0, 1), (0.0, 0)],
    };
    assert!(contest(&held).unwrap().passes());
    let report = ten_json(&held);
    let readings = report["readings"].as_array().unwrap();
    let judges: Vec<_> = readings
        .iter()
        .map(|at| (&at["read_at"], &at["judges"]))
        .collect();
    assert_eq!(
        judges,
        [
            (&json!("10:45"), &json!(false)),
            (&json!("11:45"), &json!(true))
        ]
    );
    let worth = &readings[1]["what_a_score_was_worth"][5];
    assert_eq!(
        (&worth["score"], &worth["paths"]),
        (&json!([90, 100]), &json!(4))
    );
    assert_eq!(
        worth["from_the_index"][0]["away_in_usual_moves"],
        json!(2.0)
    );
    assert!(contest(&held[..2]).is_none());
}
