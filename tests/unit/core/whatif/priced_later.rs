use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::luck::Stands;
use crate::whatif::price::tests::play;
use crate::whatif::priced_seen::priced_seen;
use time::Date;

fn day(days_left: usize, share: f64) -> PricedSeen {
    let stands = Stands {
        under: (share * 2_000.0) as usize,
        alike: 0,
        of: 2_000,
    };
    let ticks = Ticks {
        real: 100.0 + 20.0 * days_left as f64,
        middle: 100.0,
        apart: 10.0,
    };
    PricedSeen {
        date: Date::MIN,
        days_left,
        stands: [[Some(stands); ENDS.len()]; PRICED.len()],
        ticks: [[Some(ticks); ENDS.len()]; PRICED.len()],
    }
}

#[test]
fn a_day_belongs_to_the_mark_that_judges_or_to_these_and_never_to_both() {
    for days_left in [1, 2, 3] {
        let play = play(days_left);
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            (priced_seen(start), priced_later(start))
        });
        let (judged, later) = found.into_iter().next().unwrap().found.unwrap();
        assert_eq!(
            (judged.is_some(), later.is_some()),
            (days_left == 1, days_left > 1)
        );
        if let Some(later) = later {
            let later = later.unwrap();
            assert_eq!(later.days_left, days_left);
            assert!(later.stands.iter().flatten().all(Option::is_some));
        }
    }
}

#[test]
fn the_days_are_told_together_and_by_what_is_left_and_nothing_judges() {
    let even = |left: usize| (0..500).map(move |at| day(left, (at as f64 + 0.5) / 500.0));
    let narrow = (0..500).map(|at| day(3, 0.4 + at as f64 / 2_500.0));
    let seen: Vec<PricedSeen> = even(2).chain(narrow).chain(even(5)).collect();
    let told = priced_later_json(&seen);
    assert_eq!(told["judges"], json!(false));
    let days = |group: &str| told["groups"][group]["days"].as_u64().unwrap();
    let groups = GROUPS.map(|(name, _)| days(name));
    assert_eq!(groups, [1_500, 500, 500, 500]);
    let missed = |group: &str| {
        told["groups"][group]["would_miss"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(
        (missed("2_days_left"), missed("4_or_more_days_left")),
        (0, 0)
    );
    assert!(missed("3_days_left") >= 2 * PRICED.len() * ENDS.len());
    let over =
        |group: &str| told["groups"][group]["rupees_over_the_middle"]["straddle at close"].clone();
    assert_eq!(
        (over("2_days_left"), over("3_days_left")),
        (json!(2.0), json!(3.0))
    );
    let nobody = priced_later_json(&[]);
    assert_eq!(nobody["groups"][LATER]["days"], json!(0));
    assert_eq!(nobody["groups"][LATER]["marks"], json!([]));
}
