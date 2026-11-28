use super::*;

#[test]
fn the_atm_straddles_vwap_steps_to_the_strike_atm_at_each_frame_without_starting_again() {
    let day = day_of(&worked());
    for width in [1, 60] {
        let atm = values_of(&day, asked(VwapOf::AtmStraddle, width));
        let low = straddle(&worked(), LOW, width);
        let high = straddle(&worked(), HIGH, width);
        let expected: Vec<Option<f64>> = (0..day.len())
            .map(|frame| if frame < 4 { low[frame] } else { high[frame] })
            .collect();
        assert_near(
            &atm,
            &expected,
            &format!("the ATM straddle at width {width}"),
        );
    }
    let atm = values_of(&day, asked(VwapOf::AtmStraddle, 60));
    assert_near(
        &atm[4..],
        &[Some(18_040.0), added(&HIGH_CALL_60, &HIGH_PUT_60)[5]],
        "25,850 counted from 09:15",
    );
}

#[test]
fn the_atm_straddle_is_unknown_where_the_spot_is() {
    let mut dark = worked();
    dark[4].spot = 0;
    let atm = values_of(&day_of(&dark), asked(VwapOf::AtmStraddle, 60));
    assert_eq!(atm[4], None);
    assert_near(
        &atm[5..],
        &added(&HIGH_CALL_60, &HIGH_PUT_60)[5..],
        "after the spot returns",
    );
}

#[test]
fn no_value_reads_a_frame_after_its_own() {
    let mut frames = worked();
    frames.push(frame_of(LATER));
    for of in [VwapOf::Straddle { strike: HIGH }, VwapOf::AtmStraddle] {
        for width in WIDTHS {
            let whole = values_of(&day_of(&frames), asked(of, width));
            for upto in 1..frames.len() {
                let cut = values_of(&day_of(&frames[..upto]), asked(of, width));
                assert_near(
                    &cut,
                    &whole[..upto],
                    &format!("{of:?} at {width} to {upto}"),
                );
            }
        }
    }
}
