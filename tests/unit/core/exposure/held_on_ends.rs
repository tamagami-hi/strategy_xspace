use super::held_on_support::{
    ASK_AT_CLOSE, BID_AT_CLOSE, DAY, EXPIRY, LTP_AT_CLOSE, armed, held, read, run_of, settlement,
    stored_of, trade_of, trades, write_market,
};
use super::support::{hand_view, ms, view_day};
use crate::exposure::held_on::price::SETTLEMENT;
use crate::exposure::held_on::{HeldOn, HeldOnGiven};
use crate::exposure::step::ViewPart;
use crate::results::fills::{FillReason, Side};
use time::macros::time;

#[test]
fn a_lone_leg_is_read_at_the_time_exit_from_that_second_s_frame() {
    let root = tempfile::tempdir().unwrap();
    write_market(root.path(), [LTP_AT_CLOSE, BID_AT_CLOSE, ASK_AT_CLOSE]);
    let stored = stored_of(trades(Side::Sell)[..1].to_vec(), None);
    let run = run_of(
        vec![armed(DAY, time!(10:00), 2, "ce", "stop_loss")],
        "next_touch",
    );
    let row = &read(root.path(), &stored, &run)[0];
    assert_eq!(
        (row.held_to_price, row.unknown.as_deref()),
        (Some(ASK_AT_CLOSE), None)
    );
    assert_eq!(row.held_to_ts, Some(ms(DAY, time!(15:15:01))));
}

#[test]
fn a_settled_position_s_held_leg_takes_the_run_s_settlement_value_and_opens_no_day() {
    let legs = [
        held(
            1,
            0,
            time!(09:20),
            Some((time!(10:00:01), 10_400)),
            FillReason::StopLoss,
        ),
        held(
            2,
            1,
            time!(09:20),
            Some((time!(15:30), 0)),
            FillReason::Expiry,
        ),
    ];
    let trades = legs.iter().map(|leg| trade_of(leg, EXPIRY)).collect();
    let stored = hand_view(trades, vec![view_day(EXPIRY, Some(0))]);
    let stop = armed(EXPIRY, time!(10:00), 2, "ce", "stop_loss");
    let run = run_of(
        vec![stop, settlement(EXPIRY, Some(2_510_000))],
        "next_touch",
    );
    let part = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run: &run,
        kind: stored.kind,
        candle_folder: false,
    });
    assert!(part.dates().is_empty());
    let row = &part.finish()[0];
    assert_eq!(
        (row.held_to_price, row.unknown.as_deref()),
        (Some(10_000), None)
    );
    assert_eq!(row.price_basis.as_deref(), Some(SETTLEMENT));
    assert_eq!(row.held_to_ts, Some(ms(EXPIRY, time!(15:30))));
}
