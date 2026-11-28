use super::*;

#[test]
fn no_value_reads_a_frame_after_its_own() {
    let frames = worked();
    let asked = [
        VwapAsked::Straddle { strike: LOW },
        VwapAsked::Straddle { strike: HIGH },
        VwapAsked::AtmStraddle,
    ];
    for asked in asked {
        let whole = values_of(&day_of(&frames), asked);
        for upto in 1..frames.len() {
            let cut = values_of(&day_of(&frames[..upto]), asked);
            assert_near(&cut, &whole[..upto], &format!("{asked:?} to {upto}"));
        }
    }
}
