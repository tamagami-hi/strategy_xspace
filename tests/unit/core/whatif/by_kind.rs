use super::*;
use crate::whatif::ranges::tests::days;
use crate::whatif::seen::tests::Made;

fn stands(under: usize) -> Stands {
    Stands {
        under,
        alike: 0,
        of: 1_000,
    }
}

#[test]
fn a_day_is_below_a_level_when_fewer_paths_lie_under_it() {
    let days = [stands(0), stands(99), stands(100), stands(499), stands(999)];
    assert_eq!(below(&days), [2, 3, 4, 4, 4]);
    let tied = Stands {
        under: 0,
        alike: 1_000,
        of: 1_000,
    };
    assert_eq!(below(&[tied]), [0, 0, 0, 1, 1]);
}

#[test]
fn where_the_days_come_as_the_paths_do_each_level_holds_its_share_and_calmer_paths_show_it() {
    let shares = |path: fn(&mut Made) -> f64| {
        let days = days(600, |_, lively| (lively, lively), path);
        let below = below(&stands_at(&days, CLOSE));
        below.map(|days| days as f64 / 6.0)
    };
    let right = shares(Made::liveliness);
    for (share, level) in right.iter().zip(LEVELS) {
        assert!((share - level as f64).abs() < 7.0, "{right:?}");
    }
    let calm = shares(|made| 0.5 * Made::liveliness(made));
    assert!(calm[0] > 20.0 && calm[4] < 80.0, "{calm:?}");
}

#[test]
fn a_kind_is_what_the_minute_knows_and_every_day_is_of_one_kind_in_each_question() {
    let made = days(30, |_, lively| (lively, lively), Made::liveliness);
    let gaps = [-0.5, -0.49, 0.49, 0.5];
    let sizes = [0.8, 0.81, 1.24, 1.25];
    let of = |at: usize, day: Seen| Seen {
        days_left: at % 2,
        kind: Some(Kind {
            gap: gaps[at % 4],
            so_far: sizes[at % 4],
        }),
        ..day
    };
    let made: Vec<Seen> = (0..).zip(made).map(|(at, day)| of(at, day)).collect();
    let found = kinds_json(&made[..28]);
    let days = |name: &str| found[name]["close"]["days"].as_u64().unwrap();
    let far = [
        days("opened_far_below"),
        days("opened_near"),
        days("opened_far_above"),
    ];
    assert_eq!(far, [7, 14, 7]);
    let lively = [
        days("calm_so_far"),
        days("usual_so_far"),
        days("lively_so_far"),
    ];
    assert_eq!(lively, [7, 14, 7]);
    assert_eq!([days("expiry_day"), days("no_expiry_day")], [14, 14]);
    let none = kinds_json(&[]);
    assert_eq!(none["expiry_day"]["close"]["miss"], Value::Null);
    let without = Seen {
        kind: None,
        ..made[0].clone()
    };
    let found = kinds_json(&[without]);
    for name in ["opened_near", "usual_so_far", "lively_so_far"] {
        assert_eq!(found[name]["close"]["days"], json!(0));
    }
}

#[test]
fn a_gap_is_counted_in_usual_days_of_india_vix_and_the_morning_beside_its_own_usual_size() {
    let vix = 0.16;
    let usual_day = vix / 250.0_f64.sqrt();
    let opened = 25_000.0 * (0.5 * usual_day).exp();
    let kind = Kind::of((opened, 25_000.0), vix, (0.004, 0.005));
    assert!((kind.gap - 0.5).abs() < 1e-9 && (kind.so_far - 0.8).abs() < 1e-12);
}

#[test]
fn one_line_says_how_often_the_close_lay_below_each_level() {
    assert_eq!(said_of_the_levels(&[]), None);
    let days = days(40, |_, lively| (lively, lively), Made::liveliness);
    let said = said_of_the_levels(&days).unwrap();
    let begins = "On 40 days the close lay below the level that 10, 30, 50, 70, 90 of 100 paths close below on ";
    assert!(said.starts_with(begins), "{said}");
    let shares = below(&stands_at(&days, CLOSE));
    let last = format!("{:.0} in 100.", shares[4] as f64 * 2.5);
    assert!(said.ends_with(&last), "{said}");
}
