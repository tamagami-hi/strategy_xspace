use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::price::tests::{Play, play};

pub(crate) const DICE: Dice = Dice { seed: 8, paths: 53 };

pub(crate) fn drawn(threads: usize) -> (Play, Known, Behind, Picture) {
    let play = play(1);
    let known = play.world.known(&play.today, 60);
    let behind = play.world.behind(play.today.day, REMEMBERS);
    let how = (DICE, &asked(&known)[..], threads);
    let picture = picture(&known, &behind, &RULE, how).unwrap();
    (play, known, behind, picture)
}

#[test]
fn asked_for_are_the_two_at_the_money_and_two_strikes_out_on_either_side() {
    let (_, known, _, _) = drawn(1);
    let forward = known.cut().forward;
    let near = at_the_money(&known).unwrap();
    let every = known.prices().strikes.iter();
    assert!(
        every
            .clone()
            .all(|strike| (near - forward).abs() <= (strike - forward).abs())
    );
    let told: Vec<(Side, f64)> = asked(&known)
        .iter()
        .map(|asked| (asked.side, asked.strike))
        .collect();
    assert_eq!(told[..2], [(Side::Call, near), (Side::Put, near)]);
    for ((side, strike), out) in told[2..].iter().zip([-0.01, -0.02, 0.01, 0.02]) {
        assert_eq!(*side == Side::Call, out > 0.0);
        let off = (strike / forward - 1.0 - out).abs();
        assert!(off < 0.003, "{strike} for {out}");
    }
    assert_eq!(told.len(), 6);
}

#[test]
fn an_option_without_a_price_is_neither_at_the_money_nor_asked_for() {
    let (Play { world, today }, known, ..) = drawn(1);
    let near = at_the_money(&known).unwrap();
    let mut prices = known.prices().clone();
    let at = prices.strikes.iter().position(|strike| *strike == near);
    prices.calls[at.unwrap()] = None;
    let known = known.priced_as(prices);
    let other = at_the_money(&known).unwrap();
    assert!(other != near && (other - near).abs() < 101.0);
    assert!(asked(&known).iter().all(|asked| asked.strike != near));
    drop((world, today));
}

#[test]
fn a_picture_holds_the_same_three_paths_in_every_chart() {
    let (_, _, _, picture) = drawn(1);
    let spots = picture.paths.spots();
    assert_eq!(picture.edges, edges(&spots));
    let paths: Vec<usize> = picture.lines.iter().map(|line| line.path).collect();
    assert_eq!(paths, nearest(&spots, &picture.edges));
    let [call, put] = [0, 1].map(|at| &picture.options[at]);
    assert_eq!(Some(call.contract.strike), picture.strike);
    for line in &picture.lines {
        assert_eq!(Some(line.index), row(&spots.path(line.path)));
        let [call, put] = [call, put].map(|drawn| drawn.priced.columns().path(line.path));
        let sum: Vec<f32> = call.iter().zip(&put).map(|(a, b)| a + b).collect();
        assert_eq!(line.straddle, row(&sum));
    }
    for drawn in &picture.options {
        let columns = drawn.priced.columns();
        assert_eq!(drawn.edges, edges(&columns));
        for minute in [0, 40, columns.minutes() - 1] {
            let sum: f32 = columns.at(minute).iter().sum();
            let mean = sum / columns.paths() as f32;
            assert!((drawn.means[minute] - mean).abs() < 0.01);
        }
        let last = f64::from(drawn.means[0]);
        assert!((last - drawn.last.unwrap()).abs() < 0.011);
    }
}

#[test]
fn three_threads_draw_the_picture_of_one() {
    let (one, three) = (drawn(1).3, drawn(3).3);
    assert_eq!((one.paths, one.lines), (three.paths, three.lines));
    assert_eq!(one.options, three.options);
}

#[test]
fn a_path_that_was_ten_percent_away_at_any_minute_is_counted_once() {
    let spot = [
        [100.0, 100.0, 100.0],
        [109.0, 111.0, 95.0],
        [109.9, 100.0, 89.0],
    ];
    let flat = vec![0.0; 9];
    let paths = Paths::of(300, 3, [spot.concat(), flat.clone(), flat]);
    assert_eq!(halted(&paths, 100.0), 2);
    assert_eq!(halted(&paths, 101.0), 1);
}
