use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::paths::Paths;
use crate::whatif::price::tests::play;
use crate::whatif::real_way::RealWay;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

fn on_the_day(left: usize, change: impl Fn(&mut [f32])) -> Option<PaysSeen> {
    let play = play(left);
    let mut seen = None;
    asked((&play, &play.today), REMEMBERS, &[165], |start| {
        let index = start.known.moment().index as f32;
        let minutes = start.paths.minutes();
        let mut one = vec![index; minutes];
        change(&mut one);
        let two = vec![index; minutes];
        let both = one.iter().zip(&two).flat_map(|(one, two)| [*one, *two]);
        let spots: Vec<f32> = both.collect();
        let ones = vec![1.0; spots.len()];
        let paths = Paths::of(165, 2, [spots, ones.clone(), ones]);
        let way = RealWay::along(one);
        seen = pays_seen(&Start {
            paths: &paths,
            way: &way,
            ..*start
        });
    });
    seen
}

#[test]
fn a_straddle_pays_the_way_from_its_strike_to_the_average_of_the_last_half_hour() {
    let held = on_the_day(0, |_| {}).unwrap();
    let index = held.strike + 0.0;
    assert!(held.paid < 25.0 / index && held.paths == held.paid);
    assert!(held.price.is_some_and(|price| price > held.paid));
    let risen = |levels: &mut [f32]| {
        let last = levels.len();
        let half = &mut levels[last - 15..];
        half.iter_mut().for_each(|level| *level += 400.0);
    };
    let half = on_the_day(0, risen).unwrap();
    let level = half.paid * index;
    assert!((level - 200.0).abs() < 26.0, "{level}");
    let by_hand = (half.paid + held.paid) / 2.0;
    assert!((half.paths - by_hand).abs() < 1e-9);
}

#[test]
fn a_day_that_is_no_expiry_or_that_halted_pays_nothing_that_could_be_counted() {
    assert_eq!(on_the_day(1, |_| {}), None);
    let halted = on_the_day(0, |levels| levels[60..].fill(f32::NAN));
    assert_eq!(halted, None);
}

fn days(lively: f64) -> Vec<PaysSeen> {
    let mut bell = Bell::new(7);
    let day = |at: i64| {
        let date = date!(2020 - 01 - 02) + time::Duration::days(7 * at);
        PAYS_FROM.map(|start| PaysSeen {
            date,
            start,
            strike: 20_000.0,
            paths: 0.005,
            paid: 0.005 * lively * bell.drawn().abs() / 0.7979,
            price: Some(0.006),
        })
    };
    (0..330).flat_map(day).collect()
}

#[test]
fn days_drawn_as_the_paths_are_right_and_days_a_quarter_livelier_are_a_fault() {
    let right = pays_json(&days(1.0));
    assert_eq!(right["passes"], json!(true));
    let ten = &right["starts"]["10:30"];
    assert_eq!(
        (&ten["word"], &ten["all_days"]["days"]),
        (&json!("right"), &json!(330))
    );
    let years = ["up_to_2022", "after_2022"].map(|years| ten[years]["days"].as_u64().unwrap());
    assert_eq!(years.iter().sum::<u64>(), 330);
    let over = ten["all_days"]["paths_over_the_price"].as_f64().unwrap();
    assert!((over - 5.0 / 6.0).abs() < 1e-9);
    let lively = pays_json(&days(1.25));
    assert_eq!(lively["passes"], json!(false));
    assert_eq!(lively["starts"]["14:00"]["word"], json!("a_fault"));
    assert_eq!(pays_json(&[])["passes"], json!(false));
}

#[test]
fn a_miss_that_luck_may_have_made_is_not_known() {
    let of = |over_the_paths, middle_98| Paid {
        over_the_paths,
        middle_98,
    };
    assert_eq!(of(1.09, [1.01, 1.2]).word(), Word::Right);
    assert_eq!(of(1.11, [0.99, 1.3]).word(), Word::NotKnown);
    assert_eq!(of(1.11, [1.01, 1.3]).word(), Word::Fault);
    assert_eq!(of(0.85, [0.7, 0.99]).word(), Word::Fault);
}
