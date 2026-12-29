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
    let drawn = found.first_as_drawn;
    for misses in [found.first, drawn, found.as_they_stand, found.weighed] {
        assert!(misses.iter().all(|miss| *miss > 0.0 && miss.is_finite()));
    }
    assert!(found.nearest > 0.0 && found.by_chance > 0.0);
    assert!(found.first != drawn && found.nearest != found.nearest_as_drawn);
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

#[test]
fn the_ten_are_judged_by_the_rest_that_is_made_anew_at_the_reading() {
    let play = play(1);
    let mut kept = None;
    asked(
        (&play, &play.today),
        REMEMBERS,
        &[30, 150],
        |start| match &mut kept {
            None => kept = Some(KeptPicture::of(start)),
            Some(kept) => {
                let found = ten_seen(kept, start).unwrap();
                let every: Vec<usize> = (0..kept.paths.count).collect();
                let again = (&kept.paths, &every[..], 1);
                let again = onward(start.known, start.behind, start.dialled, again).unwrap();
                let levels = kept.way.column().path(0);
                let vix = start.known.india_vix().unwrap() / PERCENT;
                let nearest = nearest_now(
                    &kept.paths.spots(),
                    &kept.paths.runs[0].taken,
                    120,
                    f64::from(levels[120]),
                );
                let mut days: Vec<u32> = nearest
                    .iter()
                    .map(|path| kept.paths.runs[0].taken[*path])
                    .collect();
                days.sort_unstable();
                days.dedup();
                assert_eq!(days.len(), FIRST);
                let minutes: Vec<usize> = (15..=225).step_by(15).collect();
                let log = |from: f32, to: f32| (f64::from(to) / f64::from(from)).ln();
                let each = minutes.iter().map(|minute| {
                    let at = |path: &usize| log(again.spot(0)[*path], again.spot(*minute)[*path]);
                    let mut moved: Vec<f64> = nearest.iter().map(at).collect();
                    let real = log(levels[120], levels[120 + minute]);
                    miss(&mut moved, real) / usual_move(vix, *minute)
                });
                let by_hand = each.sum::<f64>() / minutes.len() as f64;
                assert!((found.nearest - by_hand).abs() < 1e-6, "{by_hand}");
            }
        },
    );
}
