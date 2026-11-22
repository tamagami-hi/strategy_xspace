use super::support::*;
use crate::results::fills::FillReason;
use time::macros::time;

#[test]
fn a_btst_entry_waits_for_oi_and_each_fill_is_measured_against_its_leg_s_first_trade() {
    let out = simulate("first_trade", &btst(), FIRST, NEXT);
    assert_eq!(
        fills(&out),
        [
            (
                ms(FIRST, time!(09:20:03)),
                ms(FIRST, time!(09:20)),
                9_995,
                FillReason::Entry
            ),
            (
                ms(NEXT, time!(09:16:01)),
                ms(NEXT, time!(09:16)),
                8_210,
                FillReason::TimeExit
            ),
        ]
    );
    let seen: Vec<_> = out
        .fills
        .iter()
        .map(|fill| {
            (
                fill.fill_delay_seconds,
                fill.decision.ltp,
                fill.spread_slippage,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (2, Some(10_015), Some(20 * 65)),
            (0, Some(8_000), Some(210 * 65)),
        ]
    );
    assert_eq!(out.trades[0].spread_slippage, Some(230 * 65));
    assert_eq!(out.trades[0].gross_pnl, Some((9_995 - 8_210) * 65));
    let days: Vec<_> = out.days.iter().map(|day| day.spread_slippage).collect();
    assert_eq!(days, [Some(20 * 65), Some(210 * 65)]);
}
