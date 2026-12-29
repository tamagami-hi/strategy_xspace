use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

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
        ticks: Default::default(),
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
    let under = |times: f64| {
        let mut other = play(1);
        let later = other.today.heights[90..].iter_mut();
        later.for_each(|height| *height *= times);
        let found = asked((&other, &other.today), REMEMBERS, &[30], |start| {
            priced_seen(start)
        });
        let found = found[0].found.clone().unwrap().unwrap().unwrap();
        found.stands[0].map(|stands| stands.unwrap().under)
    };
    assert!(under(3.0).iter().all(|under| *under > 150));
    assert!(under(0.3).iter().all(|under| *under < 10));
}

#[test]
fn at_the_close_of_an_expiry_day_the_real_price_is_the_settlement() {
    let play = play(0);
    let settled = |way: &[f32], strike: f64| {
        let last = way[way.len() - 30..].iter();
        let mean = last.map(|close| f64::from(*close)).sum::<f64>() / 30.0;
        ticks((mean - strike).abs())
    };
    let seen = |play: &Play| {
        let found = asked((play, &play.today), REMEMBERS, &[30, 330], |start| {
            let strike = at_the_money(start.known).unwrap();
            let real = settled(&start.way.column().path(0), strike);
            let spots = start.paths.spots();
            let each = (0..spots.paths()).map(|path| settled(&spots.path(path), strike));
            let expected = Stands::among(each, real);
            (priced_seen(start).unwrap().unwrap(), expected)
        });
        let found = found.into_iter().map(|start| start.found.unwrap());
        found.collect::<Vec<(PricedSeen, Stands)>>()
    };
    let found = seen(&play);
    for (seen, expected) in &found {
        let close = seen.stands[0][CLOSE].unwrap();
        let off = close.under.abs_diff(expected.under);
        assert!(off <= 1 + expected.alike, "{close:?} for {expected:?}");
        assert_eq!((close.of, seen.days_left), (160, 0));
        assert!(seen.stands.iter().all(|ends| ends[CLOSE].is_some()));
    }
    let mut far = play;
    far.today.logs[346..]
        .iter_mut()
        .for_each(|log| *log += 0.05);
    for (seen, expected) in seen(&far) {
        let close = seen.stands[0][CLOSE].unwrap();
        assert_eq!((close.under, expected.under), (160, 160));
        let [_, puts_1, puts_2, ..] = seen.stands.map(|ends| ends[CLOSE].unwrap());
        assert!(puts_1.under <= puts_1.of && puts_2.under <= puts_2.of);
    }
}

#[test]
fn a_price_that_is_missing_moves_the_ties_of_no_other() {
    let play = play(1);
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let legs = legs(start);
        let drawn = LegsDrawn::of(start, &legs, start.paths).unwrap();
        let mut came = real(start, &legs, ClosesBy::Settlement);
        for of in 0..PRICED.len() {
            for end in 0..ENDS.len() {
                came.ticks[of][end] = Some(drawn.at(of, came.minutes[end].unwrap())[0]);
            }
        }
        let beside = |came: &Real| {
            let seen = drawn.beside(start.known, came, &mut Ties::of(start.known));
            seen.stands
        };
        let whole = beside(&came);
        came.ticks[0][0] = None;
        (whole, beside(&came))
    });
    let (mut whole, less) = found[0].found.clone().unwrap();
    assert!(whole[0][0].take().is_some());
    assert_eq!(whole, less);
}
