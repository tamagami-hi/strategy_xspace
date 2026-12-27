use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

fn seen(change: impl Fn(&mut KeptPicture)) -> (KeptPicture, TenSeen) {
    let play = play(1);
    let mut kept = None;
    let mut found = None;
    asked(
        (&play, &play.today),
        REMEMBERS,
        &[30, 150],
        |start| match &mut kept {
            None => kept = Some(KeptPicture::of(start)),
            Some(kept) => {
                change(kept);
                found = ten_seen(kept, start);
            }
        },
    );
    (kept.unwrap(), found.unwrap())
}

#[test]
fn where_the_market_takes_a_path_the_ten_know_more_than_the_nearest_ones() {
    let (kept, found) = seen(|kept| {
        let levels = kept.paths.spots().path(40);
        kept.way = RealWay::along(levels);
    });
    assert_eq!((found.read_at, found.days_left), (150, 1));
    assert_eq!(kept.vix.len(), kept.paths.minutes());
    let best = found.worth[0][SCORES.len()];
    assert!(best.paths >= 1);
    let paths = |form: usize| {
        found.worth[form]
            .iter()
            .map(|worth| worth.paths)
            .sum::<usize>()
    };
    assert_eq!([paths(0), paths(1), paths(2)], [160; 3]);
    for misses in [found.first, found.as_they_stand, found.weighed] {
        assert!(misses.iter().all(|miss| *miss > 0.0 && miss.is_finite()));
    }
    assert!(found.nearest > 0.0 && found.by_chance > 0.0);
}

#[test]
fn a_day_that_halted_before_the_reading_is_not_read() {
    let play = play(1);
    let mut kept = None;
    let found = asked(
        (&play, &play.today),
        REMEMBERS,
        &[30, 150],
        |start| match &mut kept {
            None => {
                let mut picture = KeptPicture::of(start);
                let mut levels = picture.way.column().path(0);
                levels[80..].fill(f32::NAN);
                picture.way = RealWay::along(levels);
                kept = Some(picture);
                None
            }
            Some(kept) => ten_seen(kept, start),
        },
    );
    assert_eq!(found[1].found, Ok(None));
}

#[test]
fn weights_all_alike_give_the_plain_miss_and_a_path_without_weight_plays_no_part() {
    let values = [1.0, 4.0, 2.0, 8.0];
    let plain = miss(&mut values.to_vec(), 3.0);
    let alike = weighed_miss(&values, &[2.0; 4], 3.0);
    assert!((alike - plain).abs() < 1e-12, "{alike} {plain}");
    let more = [1.0, 4.0, 2.0, 8.0, 900.0, f64::NAN];
    let left_out = weighed_miss(&more, &[2.0, 2.0, 2.0, 2.0, 0.0, 5.0], 3.0);
    assert!((left_out - plain).abs() < 1e-12);
    let by_hand = 0.75 * 2.0 + 0.25 * 1.0 - 0.75 * 0.25 * 3.0 / (1.0 - 0.75_f64.powi(2) - 0.0625);
    let two = weighed_miss(&[1.0, 4.0], &[3.0, 1.0], 3.0);
    assert!((two - by_hand).abs() < 1e-12, "{two} {by_hand}");
}

#[test]
fn weights_fall_from_the_nearest_and_never_all_to_nothing() {
    let found = weights(&[30.0, 30.1, f64::NAN]);
    assert_eq!((found[0], found[2]), (1.0, 0.0));
    let by_hand = (-10.0 * (30.1_f64.powi(2) - 900.0)).exp();
    assert!((found[1] / by_hand - 1.0).abs() < 1e-9);
}

#[test]
fn a_path_has_moved_by_the_log_of_its_last_known_level() {
    let levels = [[100.0_f32, 100.0], [110.0, 90.0], [121.0, f32::NAN]];
    let columns = Columns::of(2, levels.as_flattened());
    assert!((moved(&columns, 0, 1, 2) - 1.1_f64.ln()).abs() < 1e-6);
    assert!((moved(&columns, 1, 0, 2) - 0.9_f64.ln()).abs() < 1e-6);
}
