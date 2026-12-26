use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

#[test]
fn the_ten_lines_are_those_a_hand_draws_from_one_session() {
    let lines = lines_of([110.0, 90.0, 103.0]);
    let expected = [
        110.0, 90.0, 103.0, 101.0, 112.0, 92.0, 121.0, 81.0, 132.0, 72.0,
    ];
    for (found, by_hand) in lines.iter().zip(expected) {
        assert!((found - by_hand).abs() < 1e-9, "{lines:?}");
    }
}

#[test]
fn a_line_counts_by_every_minute_and_not_by_the_close() {
    let mut play = play(1);
    let yesterday = play.world.days.last_mut().unwrap();
    for (at, log) in yesterday.logs.iter_mut().enumerate() {
        *log = 25_000.0_f64.ln() + [0.002, -0.002][at % 2];
    }
    let start = play.today.logs[30];
    for (at, log) in play.today.logs.iter_mut().enumerate().skip(31) {
        *log = start
            + if at == 200 {
                25_050.0_f64.ln() - start + 0.0001
            } else {
                0.0
            };
    }
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let count = |level: f32| {
            let spots = start.paths.spots();
            let hit = |path: usize| {
                let levels = spots.path(path);
                levels.iter().any(|at| *at >= level) && levels.iter().any(|at| *at <= level)
            };
            (0..spots.paths()).filter(|path| hit(*path)).count() as f64 / 160.0
        };
        let high = 25_000.0 * 0.002_f64.exp();
        (reached_seen(start).unwrap(), count(high as f32))
    });
    let (seen, by_hand) = found[0].found.clone().unwrap();
    let high = seen.lines[0];
    assert!(
        (high.paths - by_hand).abs() < 0.01,
        "{} {by_hand}",
        high.paths
    );
    let level = play.today.logs[30];
    let high_log = 25_000.0_f64.ln() + 0.002;
    assert_eq!(
        high.real,
        level <= high_log && high_log <= 25_050.0_f64.ln() + 0.0001
    );
    for (line, other) in seen.lines.iter().zip(seen.as_far_the_other_way) {
        assert!((line.away + other.away).abs() < 1e-9);
    }
}

#[test]
fn the_tenths_add_up_and_a_share_of_one_stands_in_the_last() {
    let one = |real: bool, paths: f64| Reached {
        away: 0.0,
        real,
        paths,
    };
    let held = [
        one(true, 1.0),
        one(false, 0.95),
        one(true, 0.25),
        one(false, 0.25),
    ];
    let tenths = by_tenths(&held);
    assert_eq!(
        (&tenths[9]["lines"], &tenths[9]["reached"]),
        (&json!(2), &json!(0.5))
    );
    assert_eq!(tenths[2]["the_paths_say"], json!(0.25));
    assert_eq!(tenths[5]["reached"], Value::Null);
    let day = ReachedSeen {
        date: Date::MIN,
        lines: [held[0]; LINES.len()],
        as_far_the_other_way: [held[1]; LINES.len()],
    };
    let report = reached_json(&[day.clone(), day]);
    assert_eq!(report["lines"]["each"]["pivot"]["reached"], json!(2));
    assert_eq!(
        report["as_far_the_other_way"]["each"]["pivot"]["reached"],
        json!(0)
    );
    assert_eq!(report["judges"], json!(false));
}
