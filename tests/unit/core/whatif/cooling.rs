use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE, TILT as MADE_TILT};
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

fn fallen(days_left: usize, low: usize) -> Play {
    let mut play = play(days_left);
    let start = play.today.logs[30];
    for at in 31..play.today.logs.len() {
        let fallen = (at.min(low) - 30) as f64 / (low - 30) as f64;
        let back = at.saturating_sub(low) as f64 * 0.00008;
        play.today.logs[at] = start - 0.012 * fallen + back;
    }
    play
}

#[test]
fn after_a_hard_fall_the_height_an_hour_later_is_held_against_the_rule() {
    let play = fallen(1, 100);
    let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
        let smiles = start.read.smiles();
        let by_hand = {
            let told =
                start
                    .behind
                    .told_at((100, 160), Way::Rise, &RULE, start.known.evening().vix);
            let [then, now] = [100, 160].map(|at| play.today.heights[at]);
            let movement = play.today.logs[160] - play.today.logs[100];
            (now / told.unwrap().height(then, MADE_TILT, movement)).ln()
        };
        (cooled_seen(start, &smiles).unwrap(), by_hand)
    });
    let (seen, by_hand) = found[0].found.clone().unwrap();
    let [fall, rise] = seen.ways;
    assert!(
        (fall.unwrap().real - by_hand).abs() < 0.01,
        "{fall:?} {by_hand}"
    );
    assert!(rise.is_none());
    let (alike, stands) = (fall.unwrap().alike, fall.unwrap().stands);
    assert!((2..LEAST_PATHS).contains(&alike) && stands.is_none());
    let paths = seen.joined.map(|(_, _, count)| count);
    assert!(fall.unwrap().alike as f64 <= paths[0] + paths[1]);
}

#[test]
fn a_low_after_two_on_an_expiry_day_is_not_asked() {
    let asks = |days_left: usize, low: usize| {
        let play = fallen(days_left, low);
        let logs: Vec<f64> = play.today.logs[30..].to_vec();
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            let (until, usual) = turns_until(start.known, start.behind, 30).unwrap();
            let legs = Legs {
                start,
                usual,
                until,
            };
            legs.turn(&logs, Way::Fall)
        });
        found[0].found.clone().unwrap()
    };
    assert_eq!(asks(1, 300), Some(270));
    assert_eq!(asks(1, 301), None);
    assert_eq!(asks(0, 284), Some(254));
    assert_eq!(asks(0, 285), None);
}

#[test]
fn six_counts_judge_falls_and_rises_each_by_themselves() {
    let leg = |share: f64| AfterLeg {
        real: 0.0,
        alike: 400,
        stands: Some(Stands {
            under: (share * 400.0) as usize,
            alike: 0,
            of: 400,
        }),
    };
    let day = |fall: f64, rise: f64| CooledSeen {
        date: Date::MIN,
        days_left: 1,
        ways: [Some(leg(fall)), Some(leg(rise))],
        joined: [(0.0, 0.0, 0.0); 2],
    };
    let of = |narrow: f64| -> Vec<CooledSeen> {
        let each = (0..240).map(|at| (at as f64 + 0.5) / 240.0);
        each.map(|share| day(share, 0.5 + narrow * (share - 0.5)))
            .collect()
    };
    let right = cooling_marks(&of(1.0));
    assert_eq!(right.len(), 6);
    assert_eq!(
        (right[0].band, right[2].band),
        ([4.0, 21.0], [100.0, 140.0])
    );
    assert!(right.iter().all(|mark| mark.passes));
    let failed = cooling_marks(&of(0.7));
    let failed: Vec<_> = failed.iter().filter(|mark| !mark.passes).collect();
    assert!(failed.len() == 3 && failed.iter().all(|mark| mark.group == "after_a_rise"));
}

#[test]
fn a_leg_that_is_not_hard_is_not_asked() {
    let asks = |hard: f64| {
        let mut play = fallen(1, 100);
        let start = play.today.logs[30];
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            turns_until(start.known, start.behind, 30).unwrap().1
        });
        let size = hard * HARD_LEG * found[0].found.clone().unwrap();
        for at in 31..play.today.logs.len() {
            play.today.logs[at] = start - size * (at.min(100) - 30) as f64 / 70.0;
        }
        let found = asked((&play, &play.today), REMEMBERS, &[30], |start| {
            let seen = cooled_seen(start, &start.read.smiles()).unwrap();
            seen.ways[0].is_some()
        });
        found[0].found.clone().unwrap()
    };
    assert_eq!([asks(1.02), asks(0.98)], [true, false]);
}
