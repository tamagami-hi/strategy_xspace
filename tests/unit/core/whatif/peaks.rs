use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

fn day(turns: &[(usize, f64)]) -> Vec<Option<f64>> {
    let mut closes = Vec::new();
    for two in turns.windows(2) {
        let [(from, then), (to, now)] = [two[0], two[1]];
        for at in from..to {
            let share = (at - from) as f64 / (to - from) as f64;
            closes.push(Some(then + share * (now - then)));
        }
    }
    closes.push(Some(turns[turns.len() - 1].1));
    closes
}

const FALLEN: [(usize, f64); 5] = [
    (0, 25_000.0),
    (60, 25_000.0),
    (100, 24_700.0),
    (140, 24_860.0),
    (375, 24_900.0),
];

#[test]
fn a_fast_move_that_has_given_back_a_third_starts_the_question() {
    let found = given_back(&day(&FALLEN), 1).unwrap();
    assert_eq!((found.way, found.furthest), (Way::Fall, 100));
    assert_eq!(found.start, 125);
    assert!(found.began <= 60);
    let rise = FALLEN.map(|(at, level)| (at, 50_000.0 - level));
    let rise = given_back(&day(&rise), 1).unwrap();
    assert_eq!((rise.way, rise.start), (Way::Rise, 125));
    let slow = FALLEN.map(|(at, level)| (at, 25_000.0 + (level - 25_000.0) / 2.0));
    assert_eq!(given_back(&day(&slow), 1), None);
}

#[test]
fn the_start_does_not_move_when_the_rest_of_the_day_is_another() {
    let closes = day(&FALLEN);
    let found = given_back(&closes, 0).unwrap();
    let mut other = closes.clone();
    other[found.start + 1..].fill(Some(1.0));
    assert_eq!(given_back(&other, 0), Some(found));
    other.truncate(found.start + 1 + LEAVES);
    assert_eq!(given_back(&other, 0), Some(found));
    let mut gaps = closes.clone();
    gaps[110..115].fill(None);
    assert_eq!(given_back(&gaps, 0), Some(found));
}

#[test]
fn before_a_quarter_to_ten_and_late_on_an_expiry_day_nothing_is_asked() {
    let early = [
        (0, 25_000.0),
        (10, 24_700.0),
        (20, 24_850.0),
        (375, 24_850.0),
    ];
    assert_eq!(given_back(&day(&early), 1).unwrap().start, FIRST);
    let late = |low: usize| {
        let turns = [
            (0, 25_000.0),
            (low - 30, 25_000.0),
            (low, 24_700.0),
            (375, 25_000.0),
        ];
        day(&turns)
    };
    let asks = |low: usize, left: usize| given_back(&late(low), left).map(|found| found.start);
    assert!(asks(320, 0).is_some_and(|start| start < 345));
    assert_eq!(asks(335, 0), None);
    assert!(asks(335, 1).is_some_and(|start| (345..=360).contains(&start)));
    assert_eq!(asks(355, 1), None);
}

#[test]
fn a_path_counts_from_the_minute_at_whose_end_it_reaches_the_peak() {
    let prices = [
        [9.0_f32, 9.0, 12.0, 9.0],
        [9.0, 10.0, 8.0, 9.0],
        [10.5, 11.0, 8.0, 9.99],
        [9.0, f32::NAN, 10.0, 9.0],
    ];
    let found = back_again(&Columns::of(4, prices.as_flattened()), 10.0);
    assert_eq!((found.share, found.half_by), (0.75, Some(2)));
    let none = back_again(&Columns::of(4, prices.as_flattened()), 13.0);
    assert_eq!((none.share, none.half_by), (0.0, None));
}

fn fallen(play: &mut Play, back: f64) {
    let start = play.today.logs[60];
    for at in 61..play.today.logs.len() {
        let down = (at - 60).min(40) as f64 / 40.0 * 0.012;
        let up = at.saturating_sub(100).min(60) as f64 / 60.0 * 0.012 * back;
        play.today.logs[at] = start - down + up;
    }
    for at in 1..61 {
        play.today.logs[at] = start;
    }
}

#[test]
fn a_put_after_a_fall_is_asked_for_its_peak_and_a_day_that_falls_again_reaches_it() {
    let of = |again: bool| {
        let mut play = play(1);
        fallen(&mut play, 0.7);
        if again {
            for at in 200..play.today.logs.len() {
                play.today.logs[at] -= 0.02;
            }
        }
        let closes: Vec<Option<f64>> = play.today.logs.iter().map(|log| Some(log.exp())).collect();
        let found = given_back(&closes, 1).unwrap();
        let seen = asked((&play, &play.today), REMEMBERS, &[found.start], |start| {
            peaks_seen(start, found).unwrap()
        });
        seen[0].found.clone().unwrap()
    };
    let (stays, falls) = (of(false), of(true));
    assert_eq!((stays.asked.len(), stays.found.furthest), (4, 100));
    let puts = |seen: &PeaksSeen| -> Vec<bool> {
        let puts = seen.asked.iter().filter(|asked| asked.side == Side::Put);
        puts.map(|asked| asked.again.real).collect()
    };
    assert_eq!(
        (puts(&stays), puts(&falls)),
        (vec![false; 2], vec![true; 2])
    );
    for asked in &stays.asked {
        assert!(asked.peak > 0.0 && (0.0..=1.0).contains(&asked.again.paths));
    }
}

#[test]
fn four_counts_judge_and_the_other_four_are_shown() {
    let day = |at: usize, real: bool| PeaksSeen {
        date: Date::MIN,
        found: GivenBack {
            way: Way::ALL[at % 2],
            began: 1,
            furthest: 20,
            start: 40,
        },
        asked: [Side::Put, Side::Call]
            .into_iter()
            .flat_map(|side| {
                (0..OUT.len()).map(move |out| Asked {
                    side,
                    out,
                    peak: 10.0,
                    again: AShare { real, paths: 0.25 },
                    half_by: None,
                })
            })
            .collect(),
    };
    let right: Vec<PeaksSeen> = (0..200).map(|at| day(at, at % 8 < 2)).collect();
    let marks = peak_marks(&right);
    assert_eq!(marks.len(), 8);
    let judging: Vec<&Mark> = marks.iter().filter(|mark| mark.word.is_none()).collect();
    let what: Vec<&str> = judging.iter().map(|mark| mark.what.as_str()).collect();
    let expected = [
        "near puts whose peak came back",
        "far puts whose peak came back",
        "near calls whose peak came back",
        "far calls whose peak came back",
    ];
    assert_eq!(what, expected);
    assert_eq!((judging[0].days, judging[0].band), (100, [15.0, 35.0]));
    assert_eq!(peaks_json(&right)["passes"], json!(true));
    let twice: Vec<PeaksSeen> = (0..200).map(|at| day(at, at % 4 < 2)).collect();
    assert_eq!(peaks_json(&twice)["passes"], json!(false));
    assert_eq!(peaks_json(&[])["passes"], json!(false));
}

#[test]
fn a_move_that_takes_longer_than_an_hour_is_no_fast_one() {
    let falls = |minutes: usize| {
        let low = 25_000.0 * (1.0 - 1.2 * FAST);
        let turns = [
            (0, 25_000.0),
            (60, 25_000.0),
            (60 + minutes, low),
            (300, 25_000.0),
            (375, 25_000.0),
        ];
        given_back(&day(&turns), 1).is_some()
    };
    assert!(falls(60) && !falls(80));
}

#[test]
fn the_peak_is_that_of_the_move_and_the_start_itself_is_not_its_coming_back() {
    let of = |dear: Option<usize>| {
        let mut play = play(1);
        fallen(&mut play, 0.7);
        let closes: Vec<Option<f64>> = play.today.logs.iter().map(|log| Some(log.exp())).collect();
        let found = given_back(&closes, 1).unwrap();
        let dear = dear.map(|before| found.start - before);
        dear.into_iter()
            .for_each(|at| play.today.heights[at] *= 4.0);
        let seen = asked((&play, &play.today), REMEMBERS, &[found.start], |start| {
            peaks_seen(start, found).unwrap()
        });
        let seen = seen[0].found.clone().unwrap();
        assert!(seen.found.began > 5);
        let peaks: Vec<f64> = seen.asked.iter().map(|asked| asked.peak).collect();
        let back = seen.asked.iter().filter(|asked| asked.again.real).count();
        (found.start, peaks, back)
    };
    let (start, peaks, back) = of(None);
    assert_eq!((of(Some(start - 5)).1, back), (peaks.clone(), 0));
    let (_, dearer, back) = of(Some(0));
    assert!(dearer.iter().zip(&peaks).all(|(now, then)| now > then));
    assert_eq!(back, 0);
}
