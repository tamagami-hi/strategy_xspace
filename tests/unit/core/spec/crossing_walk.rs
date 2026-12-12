use super::{Reading, Sampled, became_true, gapped};
use crate::candles::path_day::FrameGrid;
use crate::expr::{Compared, DataMode, Env, Param, ParamValue, Underlying, compile};

const EXTREME: u64 = 1_793_159_130;
const SAVED_PUT: &str = "highest(spike(\"atm_iv\", 5m, 10, 5m).up, 15m) >= param(\"k\") and atm_iv <= 0.98 * highest(atm_iv, 10m) and spot < ago(spot, 15m)";

type Part = (Option<bool>, Option<f64>);

fn env() -> Env {
    Env {
        parameters: vec![Param {
            name: "k".into(),
            value: ParamValue::Number("2".into()),
        }],
        data_mode: Some(DataMode::Ohlc),
        candle_seconds: 60,
        underlying: Underlying::Index,
        leg_ids: Vec::new(),
    }
}

fn parts(text: &str) -> Vec<Compared> {
    let program = compile(text, &env()).unwrap_or_else(|errors| panic!("{text}: {errors:?}"));
    program.comparisons().to_vec()
}

fn frame(second: u64, whole: bool, parts: &[Part]) -> Sampled {
    Sampled {
        second,
        whole: Some(whole),
        parts: parts
            .iter()
            .map(|(truth, gap)| Reading {
                truth: *truth,
                gap: *gap,
            })
            .collect(),
    }
}

fn flips(from: f64, to: f64) -> (Part, Part) {
    ((Some(from > 0.0), Some(from)), (Some(to > 0.0), Some(to)))
}

fn walked(text: &str, flipped: &[(Part, Part)]) -> Option<f64> {
    let before: Vec<Part> = flipped.iter().map(|(before, _)| *before).collect();
    let now: Vec<Part> = flipped.iter().map(|(_, now)| *now).collect();
    let compared = parts(text);
    let (was, is) = (
        frame(EXTREME, false, &before),
        frame(EXTREME + 15, true, &now),
    );
    became_true(FrameGrid::MINUTE, &compared, &was, &is).map(|at| {
        assert_eq!(at.from, EXTREME);
        at.fraction
    })
}

const THREE: [(f64, f64); 3] = [(-1.0, 3.0), (-3.0, 1.0), (-1.0, 1.0)];

fn three() -> Vec<(Part, Part)> {
    THREE.iter().map(|(from, to)| flips(*from, *to)).collect()
}

#[test]
fn and_of_three_parts_takes_effect_at_the_latest_flip() {
    let text = "spot > 25000 and vix > 13 and straddle(\"atm\") > 150";
    assert_eq!(walked(text, &three()), Some(0.75));
}

#[test]
fn or_of_three_parts_takes_effect_at_the_earliest_flip() {
    let text = "spot > 25000 or vix > 13 or straddle(\"atm\") > 150";
    assert_eq!(walked(text, &three()), Some(0.25));
}

#[test]
fn a_mixed_and_or_takes_effect_where_the_whole_first_holds() {
    let text = "spot > 25000 and (vix > 13 or straddle(\"atm\") > 150)";
    assert_eq!(walked(text, &three()), Some(0.5));
}

#[test]
fn not_over_a_part_takes_effect_where_its_part_turned_false() {
    let text = "spot > 25000 and not (vix > 13)";
    let falls = ((Some(true), Some(1.0)), (Some(false), Some(-1.0)));
    assert_eq!(walked(text, &[flips(-1.0, 3.0), falls]), Some(0.5));
}

#[test]
fn a_series_against_a_constant_or_a_parameter_has_a_gap() {
    assert!(gapped(&parts("spot > 25000")[0]));
    assert!(gapped(&parts("spot >= param(\"k\")")[0]));
    assert!(gapped(&parts("atm_iv <= 0.98 * highest(atm_iv, 10m)")[0]));
    assert!(!gapped(&parts("dte == 0")[0]));
    assert!(!gapped(&parts("dte < 1")[0]));
    assert!(!gapped(&parts("spot == 25000")[0]));
    assert!(!gapped(&parts("time >= 10:00:00")[0]));
    assert_eq!(
        walked("spot > 25000", &[flips(-1_000.0, 3_000.0)]),
        Some(0.25)
    );
}

#[test]
fn a_part_that_reaches_its_level_exactly_at_the_trigger_frame_takes_effect_there() {
    let reached = ((Some(false), Some(2.0)), (Some(true), Some(0.0)));
    assert_eq!(walked("spot <= 25000", &[reached]), Some(1.0));
}

#[test]
fn a_part_without_a_gap_that_holds_at_both_frames_keeps_its_truth() {
    let held = ((Some(true), None), (Some(true), None));
    let text = "spot > 25000 and dte == 0";
    assert_eq!(walked(text, &[flips(-1.0, 3.0), held]), Some(0.25));
}

#[test]
fn a_part_without_a_gap_that_flips_falls_back_to_the_frame() {
    let flipped = ((Some(false), None), (Some(true), None));
    let text = "spot > 25000 and dte == 0";
    assert_eq!(walked(text, &[flips(-1.0, 3.0), flipped]), None);
}

#[test]
fn a_leaf_that_is_no_comparison_or_a_not_over_more_than_a_part_falls_back_to_the_frame() {
    assert_eq!(walked("spot > 25000 and true", &[flips(-1.0, 3.0)]), None);
    let deeper = "not (spot > 25000 and vix > 13)";
    let falls = ((Some(true), Some(1.0)), (Some(false), Some(-1.0)));
    let stays = ((Some(true), Some(2.0)), (Some(true), Some(2.0)));
    assert_eq!(walked(deeper, &[falls, stays]), None);
    let unknown = ((None, None), (Some(true), Some(1.0)));
    assert_eq!(
        walked("spot > 25000 or vix > 13", &[flips(-1.0, 3.0), unknown]),
        None
    );
}

#[test]
fn the_reconstruction_must_give_the_conditions_own_truth_at_both_frames() {
    let either = "spot > 25000 or vix > 13";
    let held = ((Some(true), Some(1.0)), (Some(true), Some(1.0)));
    assert_eq!(walked(either, &[flips(-1.0, 3.0), held]), None);
    let not_after = "spot > 25000 and not (vix > 13)";
    assert_eq!(
        walked(not_after, &[flips(-1.0, 3.0), flips(-3.0, 1.0)]),
        None
    );
    let consistent = ((Some(true), Some(1.0)), (Some(false), Some(-3.0)));
    assert_eq!(
        walked(not_after, &[flips(-1.0, 3.0), consistent]),
        Some(0.25)
    );
}

#[test]
fn a_minutes_open_frame_or_a_frame_not_next_to_the_one_before_takes_effect_at_its_frame() {
    let compared = parts("spot > 25000");
    let before = [(Some(false), Some(-1.0))];
    let now = [(Some(true), Some(3.0))];
    let walk = |from: u64, to: u64| {
        became_true(
            FrameGrid::MINUTE,
            &compared,
            &frame(from, false, &before),
            &frame(to, true, &now),
        )
    };
    assert!(walk(EXTREME, EXTREME + 15).is_some());
    assert_eq!(walk(EXTREME + 30, EXTREME + 45), None);
    assert_eq!(walk(EXTREME, EXTREME + 30), None);
}

#[test]
fn parts_that_flip_at_one_fraction_are_judged_together() {
    let text = "(spot > 25000 and not (vix > 13)) or straddle(\"atm\") > 150";
    let flipped = [flips(-1.0, 1.0), flips(-1.0, 1.0), flips(-3.0, 1.0)];
    assert_eq!(walked(text, &flipped), Some(0.75));
}

#[test]
fn the_saved_puts_entry_takes_effect_where_its_last_part_turned_true() {
    assert_eq!(parts(SAVED_PUT).len(), 3);
    let below = |from: f64, to: f64| ((Some(from < 0.0), Some(from)), (Some(to < 0.0), Some(to)));
    let spiked = flips(-0.5, 1.5);
    let iv_under = below(0.004, -0.001);
    let spot_lower = below(20.0, -30.0);
    let fraction = walked(SAVED_PUT, &[spiked, iv_under, spot_lower]).unwrap();
    assert!((fraction - 0.8).abs() < 1e-12, "{fraction}");
}
