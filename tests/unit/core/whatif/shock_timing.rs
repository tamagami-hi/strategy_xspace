use super::*;
use crate::whatif::behind::runs;
use crate::whatif::cooling::{CooledSeen, cooled_seen};
use crate::whatif::judging::WHOLE;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::{Play, play};

const FROM: usize = 30;
const CLOSE: usize = 375;
const JUMP: f64 = 0.012;

fn jumping(late: impl Fn(usize) -> bool) -> Play {
    let mut play = play(1);
    for (at, day) in play.world.days.iter_mut().enumerate() {
        let mut jumps = if at % 2 == 0 { JUMP } else { -JUMP };
        for run in runs(FROM, CLOSE, WHOLE.run) {
            let jump = if late(at) { run.to - 1 } else { run.from + 2 };
            day.logs[jump..].iter_mut().for_each(|log| *log += jumps);
            jumps = -jumps;
        }
    }
    play
}

fn seen(play: &Play) -> (TimingSeen, CooledSeen) {
    let found = asked((play, &play.today), WHOLE, &[FROM], |start| {
        let smiles = start.read.smiles();
        let timing = timing_seen(start, &smiles).unwrap();
        (timing, cooled_seen(start, &smiles).unwrap())
    });
    found.into_iter().next().unwrap().found.unwrap()
}

fn paths(seen: &TimingSeen, timing: usize) -> f64 {
    let ways = seen.ways.iter().flat_map(|way| way.cooled[timing]);
    ways.map(|cooled| cooled.paths).sum()
}

#[test]
fn the_half_of_the_largest_minute_by_hand() {
    let logs = [0.0, 0.1, 0.0, 0.0, 0.0, -0.3, -0.3, -0.3, 0.5];
    assert_eq!(half_of_the_largest(&logs, (0, 4)), 0);
    assert_eq!(half_of_the_largest(&logs, (0, 6)), 1);
    assert_eq!(half_of_the_largest(&logs, (4, 8)), 1);
    assert_eq!(half_of_the_largest(&logs, (3, 7)), 0);
}

#[test]
fn a_path_stands_with_the_shocks_of_its_two_days_in_one_half_or_in_two() {
    let (one, counted) = seen(&jumping(|_| false));
    assert_eq!(paths(&one, 1), 0.0);
    assert!(paths(&one, 0) > 0.0);
    let (two, _) = seen(&jumping(|at| at % 4 < 2));
    let [same, other] = [0, 1].map(|timing| paths(&two, timing));
    assert!((0.25..4.0).contains(&(same / other)), "{same} {other}");
    let joined = |join: usize| {
        let ways = one.ways.iter();
        ways.map(|way| way.cooled[0][join])
            .fold(Cooled::default(), Cooled::with)
    };
    let of_one_day: f64 = one.ways.iter().map(|way| way.of_one_day.paths).sum();
    let every: f64 = counted.joined.iter().map(|(_, _, count)| count).sum();
    assert!(
        of_one_day > 0.0 && of_one_day < every / 10.0,
        "{of_one_day}"
    );
    let told = joined(0).paths + joined(1).paths + of_one_day;
    assert_eq!(told, every);
    for join in [0, 1] {
        assert!(joined(join).paths <= counted.joined[join].2);
    }
}

#[test]
fn the_mean_and_the_spread_are_those_of_the_paths() {
    let of = [1.0, 3.0].map(Cooled::of);
    let both = of[0].with(of[1]);
    assert_eq!(both.paths, 2.0);
    assert_eq!([both.mean(), both.spread()], [Some(2.0), Some(1.0)]);
    assert_eq!(Cooled::default().mean(), None);
}
