use super::*;

fn traded_with(slippage_paise: u32) -> Day {
    let mut script = day_of_ce();
    let mut sim = sim(slippage_paise, frame(9, 4));
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    walk(&mut sim, &mut script, close, frame(1, 2));
    sim.exit(&script, frame(1, 2), 0, FillReason::StopLoss)
        .unwrap();
    walk(&mut sim, &mut script, frame(1, 2), frame(1, 4));
    sim.close_day()
}

#[test]
fn a_candle_price_off_the_tick_is_rounded_to_it_against_the_strategy() {
    assert_eq!(
        prices(&traded_with(3)),
        [(Side::Sell, 10_145), (Side::Buy, 10_105)]
    );
    assert_eq!(
        prices(&traded_with(5)),
        [(Side::Sell, 10_145), (Side::Buy, 10_105)]
    );
    assert_eq!(
        prices(&traded_with(0)),
        [(Side::Sell, 10_150), (Side::Buy, 10_100)]
    );
}

#[test]
fn the_tick_rounds_a_sale_down_and_a_purchase_up_and_leaves_a_price_on_it() {
    assert_eq!(on_tick(10_147, 5, Side::Sell), 10_145);
    assert_eq!(on_tick(10_147, 5, Side::Buy), 10_150);
    assert_eq!(on_tick(10_145, 5, Side::Sell), 10_145);
    assert_eq!(on_tick(10_145, 5, Side::Buy), 10_145);
    assert_eq!(on_tick(-47, 5, Side::Sell), -50);
    assert_eq!(on_tick(10_147, 1, Side::Buy), 10_147);
}
