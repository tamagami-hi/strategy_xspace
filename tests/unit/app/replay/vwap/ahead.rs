use super::*;

#[test]
fn no_value_reads_a_frame_after_its_own() {
    let mut frames = worked();
    frames.push(frame_of(LATER));
    for strike in [LOW, HIGH] {
        for width in WIDTHS {
            let whole = values_of(&day_of(&frames), asked(strike, width));
            for upto in 1..frames.len() {
                let cut = values_of(&day_of(&frames[..upto]), asked(strike, width));
                assert_near(
                    &cut,
                    &whole[..upto],
                    &format!("{strike} at {width} to {upto}"),
                );
            }
        }
    }
}
