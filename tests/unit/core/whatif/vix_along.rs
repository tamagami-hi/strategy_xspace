use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

#[test]
fn a_path_s_volatility_changes_as_that_of_the_days_it_was_lent() {
    let mut play = play(1);
    for (at, day) in play.world.days.iter_mut().enumerate() {
        day.climbs = (at % 7) as f64 / 10.0 - 0.3;
    }
    asked((&play, &play.today), REMEMBERS, &[60], |start| {
        let (paths, behind) = (start.paths, start.behind);
        let along = |minute: usize| vix_along(paths, behind, minute);
        assert!(along(0).iter().all(|changed| *changed == 0.0));
        for path in [0, 17, 159] {
            let each = |run: usize, (from, to): (usize, usize)| {
                let day = paths.runs[run].taken[path] as usize;
                let walk = behind.walk(&behind.alike()[day]);
                (walk.vix(to).unwrap() / walk.vix(from).unwrap()).ln()
            };
            let by_hand = [
                (30, each(0, (60, 90))),
                (60, each(0, (60, 120))),
                (100, each(0, (60, 120)) + each(1, (120, 160))),
            ];
            for (minute, by_hand) in by_hand {
                let found = f64::from(along(minute)[path]);
                assert!((found - by_hand).abs() < 1e-6, "{found} {by_hand}");
            }
        }
        let spread = along(100);
        assert!(spread.iter().any(|changed| *changed != spread[0]));
    });
}
