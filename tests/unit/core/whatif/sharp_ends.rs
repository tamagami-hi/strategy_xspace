use super::*;
use crate::whatif::judging::WHOLE;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

const NOW: usize = 100;
const LEVEL: f64 = 25_000.0;

fn sharp(took: usize, since: usize) -> Option<Sharp> {
    Some(Sharp {
        way: Way::Fall,
        began: NOW - since - took,
        furthest: NOW - since,
    })
}

#[test]
fn a_start_stands_after_the_last_sharp_move_by_its_length_and_its_age() {
    for (took, since, after) in [
        (15, 15, After::FastAndYoung),
        (1, 0, After::FastAndYoung),
        (16, 15, After::BetweenAndYoung),
        (30, 0, After::BetweenAndYoung),
        (31, 15, After::SlowAndYoung),
        (5, 16, After::Old),
        (60, 16, After::Old),
    ] {
        assert_eq!(After::of(sharp(took, since), NOW), after, "{took} {since}");
    }
    assert_eq!(After::of(None, NOW), After::NoneYet);
}

#[test]
fn it_is_asked_every_quarter_of_an_hour_from_a_quarter_to_ten_to_a_quarter_to_three() {
    let starts = sharp_starts();
    assert_eq!((starts[0], starts[1]), (30, 45));
    assert_eq!((starts.last(), starts.len()), (Some(&330), 21));
}

fn goes(moved: f64, then: f64) -> Play {
    let mut play = play(1);
    let logs = &mut play.today.logs;
    logs.fill(LEVEL.ln());
    for (at, log) in logs.iter_mut().enumerate() {
        let gone = (at.saturating_sub(20).min(5) as f64 / 5.0) * moved;
        *log += (1.0 + gone / LEVEL).ln() + if at > 30 { then } else { 0.0 };
    }
    play
}

fn seen(play: &Play, start: usize) -> SharpSeen {
    let found = asked((play, &play.today), WHOLE, &[start], |start| {
        sharp_seen(start).unwrap()
    });
    found.into_iter().next().unwrap().found.unwrap()
}

#[test]
fn an_end_beyond_the_middle_nine_tenths_is_told_by_the_way_the_move_went() {
    const FAR: f64 = 0.05;
    let [out, back] = [End::AsTheMoveWent, End::AgainstTheMove].map(|end| [Some(end); 2]);
    for (moved, then, ends) in [
        (60.0, 0.0, [Some(End::Inside); 2]),
        (60.0, FAR, out),
        (60.0, -FAR, back),
        (-60.0, FAR, back),
        (-60.0, -FAR, out),
    ] {
        let seen = seen(&goes(moved, then), 30);
        assert_eq!(
            (seen.after, seen.ends),
            (After::FastAndYoung, ends),
            "{moved} {then}"
        );
    }
    let small = seen(&goes(49.0, FAR), 30);
    assert_eq!(small.after, After::NoneYet);
    assert_ne!(small.ends[0], Some(End::Inside));
    assert_eq!(seen(&goes(60.0, 0.0), 45).after, After::Old);
    assert_eq!(seen(&goes(50.0, 0.0), 30).after, After::FastAndYoung);
    let begins = |below: &[usize]| {
        let mut play = goes(0.0, 0.0);
        for minute in below {
            play.today.logs[*minute] = (LEVEL - 60.0).ln();
        }
        seen(&play, 30).after
    };
    assert_eq!(begins(&[0, 1]), After::NoneYet);
    assert_eq!(begins(&[0, 1, 2]), After::Old);
    let late = seen(&goes(60.0, 0.0), 330);
    assert_eq!((late.ends[0], late.ends[1]), (Some(End::Inside), None));
}

fn day(year: i32, at: u16, after: After, ends: &[End]) -> Vec<SharpSeen> {
    let date = Date::from_ordinal_date(year, 1 + at).unwrap();
    let of = |end: &End| SharpSeen {
        date,
        after,
        ends: [Some(*end), None],
    };
    ends.iter().map(of).collect()
}

#[test]
fn every_day_counts_once_and_its_starts_stand_beside_it() {
    use End::{AgainstTheMove, AsTheMoveWent, Inside};
    let one = day(2021, 3, After::FastAndYoung, &[AsTheMoveWent]);
    let four = [AgainstTheMove, Inside, Inside, Inside];
    let other = day(2022, 3, After::FastAndYoung, &four);
    let without = day(2022, 4, After::NoneYet, &[AsTheMoveWent, Inside]);
    let json = sharp_json(&[one, other, without].concat());
    let fast = &json["all_years"]["30_minutes"]["fast_and_young"];
    assert_eq!((&fast["days"], &fast["starts"]), (&json!(2), &json!(5.0)));
    assert_eq!(fast["outside"], 0.625);
    assert_eq!(fast["outside_as_the_move_went"], 0.5);
    assert_eq!(fast["outside_against_the_move"], 0.125);
    assert_eq!(fast["outside_with_every_start_once"], 0.4);
    let none = &json["by_year"]["2022"]["30_minutes"]["no_sharp_move_yet"];
    assert_eq!(none["outside"], 0.5);
    assert_eq!(none["outside_as_the_move_went"], Value::Null);
    let first = &json["by_year"]["2021"]["30_minutes"];
    assert_eq!(first["fast_and_young"]["outside"], 1.0);
    assert_eq!(first["slow_and_young"]["outside"], Value::Null);
    assert_eq!(first["a_number_may_be_proposed"], Value::Null);
    let later = &json["all_years"]["60_minutes"];
    assert_eq!(later["fast_and_young"]["days"], 0);
    assert!(later.get("a_number_may_be_proposed").is_none());
    assert_eq!(json["judges"], false);
}

fn proposed(fast: impl Fn(u16) -> bool, slow: impl Fn(u16) -> Option<bool>) -> (Value, f64) {
    let end = |outside: bool| match outside {
        true => End::AgainstTheMove,
        false => End::Inside,
    };
    let days = (0..300).flat_map(|at| {
        let fast = day(2022, at, After::FastAndYoung, &[end(fast(at))]);
        let slow = slow(at).map(end);
        let slow = day(2022, at, After::SlowAndYoung, slow.as_slice());
        fast.into_iter().chain(slow)
    });
    let json = sharp_json(&days.collect::<Vec<SharpSeen>>());
    let told = &json["all_years"]["30_minutes"];
    let above = told["fast_above_slow_in_so_many_redraws"].as_f64().unwrap();
    (told["a_number_may_be_proposed"].clone(), above)
}

#[test]
fn a_number_may_be_proposed_only_if_many_lie_outside_and_more_than_after_slow_moves() {
    let every = |nth: u16| move |at: u16| at.is_multiple_of(nth);
    let slow = |nth: u16| move |at: u16| Some(at.is_multiple_of(nth));
    assert_eq!(proposed(every(5), slow(20)), (json!(true), 1.0));
    let (alike, above) = proposed(every(5), slow(5));
    assert_eq!((alike, above), (json!(false), 0.0));
    let (few, above) = proposed(every(10), slow(50));
    assert!(above > 0.9);
    assert_eq!(few, false);
    let seldom = |at: u16| (at < 60).then_some(at.is_multiple_of(2));
    let (fewer, above) = proposed(every(5), seldom);
    assert_eq!((fewer, above < 0.01), (json!(false), true), "{above}");
}
