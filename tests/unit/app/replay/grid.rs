use super::*;

const SECONDS: [u64; 6] = [10, 11, 14, 15, 16, 20];

#[test]
fn a_gap_is_the_missing_seconds_between_two_frames() {
    assert_eq!(gaps(&SECONDS), [(12, 13), (17, 19)]);
    assert_eq!(gaps(&[10, 11, 12]), [] as [(u64, u64); 0]);
    assert_eq!(gaps(&[]), [] as [(u64, u64); 0]);
}

#[test]
fn a_move_crosses_only_the_gaps_inside_it() {
    assert_eq!(crossed(&SECONDS, 10, 14), [(12, 13)]);
    assert_eq!(crossed(&SECONDS, 11, 20), [(12, 13), (17, 19)]);
    assert_eq!(crossed(&SECONDS, 14, 16), [] as [(u64, u64); 0]);
    assert_eq!(crossed(&SECONDS, 15, 19), [] as [(u64, u64); 0]);
}

#[test]
fn on_a_candle_day_only_a_missing_minute_is_a_gap() {
    let closes = [60, 120, 180, 300, 360, 540];
    assert_eq!(gaps_every(&closes, 60), [(240, 240), (420, 480)]);
    assert_eq!(gaps(&closes).len(), 5);
    assert_eq!(crossed_every(&closes, 60, 300, 60), [(240, 240)]);
    assert_eq!(crossed_every(&closes, 300, 360, 60), [] as [(u64, u64); 0]);
}

#[test]
fn a_candle_grid_says_its_step_and_an_archive_grid_does_not() {
    let candle = candle_grid(&[60, 120, 240], 60);
    assert_eq!(candle["step_seconds"], 60);
    assert_eq!(candle["gaps"], serde_json::json!([[180_000, 180_000]]));
    assert_eq!(candle["seconds"], 3);
    assert!(grid_view(&[60, 120]).get("step_seconds").is_none());
}
