use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::fades::GAP;
use crate::whatif::judging::tests::asked;
use crate::whatif::own_part::{OwnPartSeen, own_part_json, own_part_seen};
use crate::whatif::price::tests::{Play, play};

const FROM: usize = 30;
const HOUR: usize = 0;

fn seen(play: &Play) -> OwnPartSeen {
    let found = asked((play, &play.today), REMEMBERS, &[FROM], |start| {
        own_part_seen(start, |_| Some(RULE)).unwrap()
    });
    found.into_iter().next().unwrap().found.unwrap()
}

fn wide(among: Option<Among>) -> Option<f64> {
    let [low, _, _, _, high] = among?.at;
    Some(high - low)
}

fn widths(end: &AtAnEnd) -> Vec<[f64; PIECES.len()]> {
    let each = end.pieces.iter().filter_map(|pieces| {
        let widths: Option<Vec<f64>> = pieces.iter().map(|piece| wide(*piece)).collect();
        widths?.try_into().ok()
    });
    let each: Vec<_> = each.collect();
    assert!(!each.is_empty());
    each
}

#[test]
fn a_tilt_that_wanders_widens_the_far_places_by_the_tilt_alone() {
    let mut wild = play(1);
    for (at, day) in wild.world.days.iter_mut().enumerate() {
        day.leans = [0.4, -0.4][at / 4 % 2];
    }
    let [calm, wild] = [play(1), wild].map(|play| seen(&play).ends[HOUR].clone().unwrap());
    for (calm, wild) in widths(&calm).into_iter().zip(widths(&wild)) {
        let [height, tilt, bend, shift] = std::array::from_fn(|piece| wild[piece] - calm[piece]);
        assert!(tilt > 0.02, "{tilt}");
        for still in [height, bend, shift] {
            assert!(still.abs() < tilt / 5.0, "{still} beside {tilt}");
        }
    }
    let tilt = |end: &AtAnEnd| wide(end.small[TILT]).unwrap();
    let [calm_tilt, wild_tilt] = [&calm, &wild].map(tilt);
    assert!(
        wild_tilt > 5.0 * calm_tilt.max(1e-4),
        "{calm_tilt} {wild_tilt}"
    );
    let [calm, wild] = [&calm, &wild].map(|end| {
        let year = end.years[&2022];
        year.small[TILT] / year.weight
    });
    assert!(calm.abs() < 1e-3, "{calm}");
    assert!((wild - 0.4 * 60.0 / 375.0).abs() < 1e-3, "{wild}");
}

#[test]
fn one_shift_moves_a_dearer_place_by_a_smaller_share_than_a_ratio_does() {
    let mut dearer = play(1);
    for (at, day) in dearer.world.days.iter_mut().enumerate() {
        let times = [1.3, 1.0][at / 4 % 2];
        day.heights[FROM + 1..]
            .iter_mut()
            .for_each(|height| *height *= times);
    }
    let end = seen(&dearer).ends[HOUR].clone().unwrap();
    for widths in widths(&end) {
        let (ratio, shift) = (widths[0], widths[SHIFT]);
        assert!(ratio > 0.1, "{ratio}");
        assert!((0.3..0.97).contains(&(shift / ratio)), "{shift} of {ratio}");
    }
}

#[test]
fn the_real_day_s_small_moves_are_told_beside_the_lent_ones() {
    let mut ran = play(1);
    ran.today.runs_ahead = 0.002;
    let seen = [play(1), ran].map(|play| seen(&play));
    let [still, moved] = seen.each_ref().map(|seen| {
        let gap = seen.ends[HOUR].as_ref().unwrap().small[GAP];
        gap.unwrap().real
    });
    assert!(still.abs() < 1e-5, "{still}");
    assert!((moved - 0.002 * 60.0 / 375.0).abs() < 1e-5, "{moved}");
    let told = own_part_json(&seen);
    let hour = &told["groups"]["1_day_left"]["all_years"]["60_minutes"];
    let named = |piece: &&str| {
        hour.get(format!("paths_two_places_above_{piece}"))
            .is_some()
    };
    assert!(PIECES.iter().all(named));
    let gap = &hour["small_moves"][SMALL_MOVES[GAP]];
    assert_eq!(gap["days"], 2);
    let apart = &gap["middle_distance"];
    assert!(apart["real"].is_f64() && apart["lent"].is_f64(), "{gap}");
    let years = hour["lenders_by_their_year"].as_object().unwrap();
    for year in years.values() {
        let far = &year["how_far_its_small_moves_go"];
        assert!(far[SMALL_MOVES[TILT]].is_f64(), "{far}");
    }
}
