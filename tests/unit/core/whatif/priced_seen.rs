use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

const GONE: f32 = f32::NAN;

#[test]
fn a_price_on_a_path_is_in_ticks_and_a_halted_path_lies_beyond_on_its_side() {
    let prices = [
        [10.0, 10.0, 10.0, 10.0, 10.0],
        [9.0, 9.0, 12.0, 9.0, 0.004],
        [12.03, GONE, GONE, GONE, 0.004],
    ];
    let index = [[1.0; 5], [1.0; 5], [1.0, GONE, GONE, 1.0, 1.0]];
    let spots = Columns::of(5, index.as_flattened());
    let found = drawn(prices.as_flattened(), (&spots, 2));
    let halted = [f64::NEG_INFINITY, f64::INFINITY];
    assert_eq!((found[0], &found[1..3]), (241.0, &halted[..]));
    assert!(found[3].is_nan());
    assert_eq!((found[4], found.len()), (1.0, 5));
}

#[test]
fn on_a_day_near_its_expiry_five_prices_stand_among_their_paths_at_two_ends() {
    let near = play(1);
    let found = asked((&near, &near.today), REMEMBERS, &[30, 300, 330], |start| {
        priced_seen(start)
    });
    let found: Vec<PricedSeen> = found
        .into_iter()
        .map(|day| day.found.unwrap().unwrap().unwrap())
        .collect();
    for stands in &found[0].stands {
        for stands in stands {
            let stands = stands.unwrap();
            assert_eq!((stands.alike, stands.of), (0, 160));
        }
    }
    let hours = |day: &PricedSeen| day.stands.map(|ends| ends.map(|end| end.is_some()));
    assert_eq!(hours(&found[1]), [[true, true]; PRICED.len()]);
    assert_eq!(hours(&found[2]), [[false, true]; PRICED.len()]);
    let mut far = play(1);
    far.today.day.days_left = 2;
    let start = |days_left: usize| days_left <= MOST_DAYS_LEFT;
    assert!(start(1) && !start(far.today.day.days_left));
}

#[test]
fn both_groups_judge_together_and_each_closes_itself_alone() {
    let day = |days_left: usize, share: f64| PricedSeen {
        date: Date::MIN,
        days_left,
        stands: [[Some(Stands {
            under: (share * 2_000.0) as usize,
            alike: 0,
            of: 2_000,
        }); ENDS.len()]; PRICED.len()],
    };
    let even = |days_left: usize| (0..500).map(move |at| day(days_left, (at as f64 + 0.5) / 500.0));
    let right: Vec<PricedSeen> = even(0).chain(even(1)).collect();
    let marks = priced_marks(&right);
    assert!(holds(&marks) && marks.iter().all(|mark| mark.passes));
    assert_eq!(marks.len(), 3 * PRICED.len() * ENDS.len() * 4);
    let calm = (0..100).map(|at| day(1, 0.4 + at as f64 / 500.0));
    let lopsided: Vec<PricedSeen> = right.iter().cloned().chain(calm).collect();
    let marks = priced_marks(&lopsided);
    let failed = |group: &str| marks.iter().any(|mark| mark.group == group && !mark.passes);
    assert!(holds(&marks) && failed(LEFT[1]) && !failed(LEFT[0]));
    assert_eq!(watched(&marks), 0);
    let low = (0..10).map(|at| day(at % 2, 0.0));
    let between: Vec<PricedSeen> = right.iter().cloned().chain(low).collect();
    let marks = priced_marks(&between);
    assert!(holds(&marks));
    assert_eq!(watched(&marks), PRICED.len() * ENDS.len());
}

#[test]
fn the_real_price_is_that_of_the_end_and_not_of_the_start() {
    let mut dearer = play(1);
    dearer.today.heights[90..]
        .iter_mut()
        .for_each(|height| *height *= 3.0);
    let found = asked((&dearer, &dearer.today), REMEMBERS, &[30], |start| {
        priced_seen(start)
    });
    let found = found[0].found.clone().unwrap().unwrap().unwrap();
    let [an_hour_later, close] = found.stands[0].map(Option::unwrap);
    assert!(an_hour_later.under > 150 && close.under > 150);
}
