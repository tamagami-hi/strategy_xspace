use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;
use crate::whatif::real_way::RealWay;
use time::macros::date;

const UNTIL: usize = 40;

fn made(of: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let minutes = (0..=UNTIL).flat_map(|minute| (0..12).map(move |path| (minute, path)));
    minutes.map(|(minute, path)| of(minute, path)).collect()
}

#[test]
fn the_closest_path_is_the_one_a_count_by_hand_finds_with_all_that_is_said_of_it() {
    let real: Vec<f32> = (0..=UNTIL).map(|_| 1_000.0).collect();
    let real = Columns::of(1, &real);
    let steady = |path: usize| 1_002.0 + path as f32;
    let paths = made(|minute, path| match (path, minute) {
        (11, 0..=30) => 1_020.0,
        (11, _) => 1_000.0,
        _ => steady(path),
    });
    let found = closest(&Columns::of(12, &paths), &real, (UNTIL, 8.0));
    assert_eq!((found.path, found.average, found.largest), (0, 0.25, 0.25));
    assert!(found.holds_the_high && found.holds_the_low);
    assert_eq!((found.among_the_ten, found.stayed_from), (1.0, Some(15)));
    let late = made(|minute, path| match (path, minute) {
        (11, 0..=20) => 1_012.0,
        (11, _) => 1_000.0,
        (_, 0..=20) => steady(path),
        _ => 1_030.0,
    });
    let found = closest(&Columns::of(12, &late), &real, (UNTIL, 8.0));
    assert_eq!((found.path, found.largest), (11, 1.5));
    assert!(!found.holds_the_high && found.holds_the_low);
    assert_eq!(found.stayed_from, Some(21));
    assert!((found.among_the_ten - 20.0 / 26.0).abs() < 1e-12);
    let mut ended = made(|_, path| steady(path));
    ended[12 * 30] = f32::NAN;
    assert_eq!(
        closest(&Columns::of(12, &ended), &real, (UNTIL, 8.0)).path,
        1
    );
}

#[test]
fn a_bell_s_paths_have_the_size_asked_for_after_every_minute() {
    let play = play(1);
    asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let (size, count) = (0.01, 4_000);
        let levels = bell_paths(start.behind, (25_000.0, size), (30, 345, count), 3);
        let columns = Columns::of(count, &levels);
        assert_eq!(columns.minutes(), 346);
        for minute in [1, 60, 345] {
            let logs = columns.at(minute).iter();
            let logs: Vec<f64> = logs
                .map(|level| (f64::from(*level) / 25_000.0).ln())
                .collect();
            let square = logs.iter().map(|log| log * log).sum::<f64>() / count as f64;
            let wanted = start.behind.usual(size, (30, 30 + minute));
            assert!((square.sqrt() / wanted - 1.0).abs() < 0.04, "{minute}");
        }
        let again = bell_paths(start.behind, (25_000.0, size), (30, 345, count), 3);
        assert_eq!(levels, again);
    });
}

#[test]
fn a_day_that_takes_one_of_its_own_paths_finds_it_and_a_halted_morning_finds_none() {
    let play = play(1);
    asked((&play, &play.today), REMEMBERS, &[150], |start| {
        let seen = |levels: Vec<f32>| {
            let way = RealWay::along(levels);
            stays_seen(&Start {
                way: &way,
                ..*start
            })
        };
        let own = start.paths.spots().path(40);
        let found = seen(own.clone()).unwrap();
        assert_eq!((found.ours.path, found.ours.average), (40, 0.0));
        assert!(found.bell.average > 0.0 && found.usual > 0.0);
        let mut days = start.paths.runs[0].taken.clone();
        days.sort_unstable();
        days.dedup();
        assert!(days.len() < start.paths.count);
        assert_eq!(found.past_days, days.len());
        assert_ne!(found.bell, found.bell_of_as_many_days);
        let mut halted = own;
        halted[10..].fill(f32::NAN);
        assert_eq!(seen(halted), None);
    });
}

fn days(ours: f64, bell: f64) -> Vec<StaysSeen> {
    let one = |average: f64| Closest {
        path: 0,
        average,
        largest: 3.0 * average,
        holds_the_high: true,
        holds_the_low: false,
        among_the_ten: 0.5,
        stayed_from: Some(60),
    };
    let day = |at: i64| {
        let more = [0.0, 0.05][at as usize % 2];
        STAYS_FROM.map(|start| StaysSeen {
            date: date!(2021 - 01 - 04) + time::Duration::days(at),
            start,
            usual: 200.0,
            ours: one(ours + more),
            bell: one(bell),
            past_days: 700 + at as usize % 2 * 100,
            bell_of_as_many_days: one(bell + 0.10),
        })
    };
    (0..60).flat_map(day).collect()
}

#[test]
fn the_mark_holds_where_ours_lies_closer_than_the_bell_s_at_a_quarter_to_ten() {
    let near = stays_json(&days(0.10, 0.20));
    assert_eq!(near["passes"], json!(true));
    let told = &near["starts"]["09:45"];
    assert_eq!((&told["judges"], &told["days"]), (&json!(true), &json!(60)));
    let points = told["the_closest"]["average_in_points"].as_f64().unwrap();
    assert!((points - 25.0).abs() < 1e-9);
    assert_eq!(
        told["the_closest"]["middle_day_stays_among_them_after_minutes"],
        json!(60)
    );
    assert_eq!(near["starts"]["14:00"]["judges"], json!(false));
    let far = stays_json(&days(0.18, 0.20));
    assert_eq!(far["passes"], json!(false));
    let told = &far["starts"]["09:45"];
    assert_eq!(told["different_past_days"], json!(750.0));
    let beside = &told["of_a_bell_with_one_path_a_past_day"];
    assert_eq!(beside["nearer_than_the_bell_s_in"], json!(1.0));
    assert_eq!(beside["judges"], json!(false));
    assert_eq!(stays_json(&[])["passes"], json!(false));
}
