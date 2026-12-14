use super::{CandlePoint, FillCandle, FillFrame, beyond_the_fill};
use crate::results::fills::{FillReason, Side};
use crate::results::support::trade;

fn bar() -> FillCandle {
    FillCandle {
        fill_id: 5,
        minute_start: 1_785_296_400_000,
        open: 7_000,
        high: 32_950,
        low: 6_990,
        close: 32_900,
        frame: FillFrame::Extreme2,
        point: CandlePoint::High,
        between: None,
        floored: false,
    }
}

#[test]
fn a_short_legs_stop_reads_how_far_the_bars_high_went_past_its_fill() {
    let mut stopped = trade(1);
    stopped.exit_reason = FillReason::StopLoss;
    stopped.exit_price = Some(12_514);
    assert_eq!(beyond_the_fill(&stopped, &bar()), Some(20_436));
}

#[test]
fn a_long_legs_trail_reads_its_bars_low_and_a_fill_past_the_extreme_reads_below_0() {
    let mut stopped = trade(1);
    stopped.side = Side::Buy;
    stopped.exit_reason = FillReason::Trail;
    stopped.exit_price = Some(7_100);
    assert_eq!(beyond_the_fill(&stopped, &bar()), Some(110));
    stopped.exit_reason = FillReason::OverallSl;
    stopped.exit_price = Some(6_940);
    assert_eq!(beyond_the_fill(&stopped, &bar()), Some(-50));
}

#[test]
fn an_exit_that_is_no_stop_or_has_no_price_reads_none() {
    let mut exit = trade(1);
    for reason in [FillReason::TimeExit, FillReason::Target, FillReason::Signal] {
        exit.exit_reason = reason;
        assert_eq!(beyond_the_fill(&exit, &bar()), None);
    }
    exit.exit_reason = FillReason::StopLoss;
    exit.exit_price = None;
    assert_eq!(beyond_the_fill(&exit, &bar()), None);
}
