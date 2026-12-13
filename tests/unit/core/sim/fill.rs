use super::*;
use crate::results::fills::{Fill, FillReason};
use crate::sim::book::Sim;
use crate::sim::order::Refusal;
use crate::sim::support::{CE, CLOSE, OPEN, Script, context, order};

fn sim(model: Model) -> Sim<'static> {
    let mut context = context();
    context.model = model;
    Sim::new(context, "NIFTY", 1, 1)
}

fn quoted() -> Script {
    let mut script = Script::default();
    script.quote(CE, OPEN, 10_170, 10_150, 10_190);
    script.quote(CE, OPEN + 1, 10_160, 10_140, 10_180);
    script
}

fn ms(second: u64) -> i64 {
    (second * 1000) as i64
}

fn sold(model: Model, script: &mut Script) -> Fill {
    let mut sim = sim(model);
    script.at_now(OPEN);
    sim.decide(&*script, OPEN, order(CE, 0, Side::Sell, FillReason::Entry))
        .unwrap();
    assert!(sim.has_pending(0) && !sim.is_open(0));
    assert_eq!(
        sim.decide(&*script, OPEN, order(CE, 0, Side::Sell, FillReason::Entry)),
        Err(Refusal::Pending)
    );
    script.at_now(OPEN + 1);
    sim.fill_pending(&*script, OPEN + 1);
    assert!(sim.is_open(0));
    sim.close_day().fills[0].clone()
}

#[test]
fn same_touch_fills_at_the_decision_seconds_touch_with_no_delay() {
    let fill = sold(Model::SAME_TOUCH, &mut quoted());
    assert_eq!((fill.ts, fill.decision_ts), (ms(OPEN), ms(OPEN)));
    assert_eq!(fill.fill_price, 10_150);
    assert_eq!(fill.spread_slippage, Some(20 * 65));
    assert_eq!(fill.fill_delay_seconds, 0);
    assert_eq!(fill.displayed_qty, Some(1_800));
}

#[test]
fn ltp_fills_at_the_decision_seconds_ltp_with_no_slippage_and_no_displayed_quantity() {
    let fill = sold(Model::Ltp, &mut quoted());
    assert_eq!((fill.ts, fill.decision_ts), (ms(OPEN), ms(OPEN)));
    assert_eq!(fill.fill_price, 10_170);
    assert_eq!(fill.spread_slippage, Some(0));
    assert_eq!(fill.fill_delay_seconds, 0);
    assert_eq!(
        (fill.displayed_qty, fill.exceeded_displayed_qty),
        (None, false)
    );
}

#[test]
fn next_touch_still_fills_at_the_next_seconds_touch() {
    let fill = sold(Model::NEXT_TOUCH, &mut quoted());
    assert_eq!((fill.ts, fill.fill_price), (ms(OPEN + 1), 10_140));
    assert_eq!(fill.fill_delay_seconds, 0);
}

#[test]
fn a_per_second_sale_under_5_paise_fills_where_its_model_prices_it() {
    let mut script = Script::default();
    script.quote(CE, OPEN, 3, 2, 4);
    script.quote(CE, OPEN + 1, 3, 1, 4);
    for (model, price) in [
        (Model::SAME_TOUCH, 2),
        (Model::NEXT_TOUCH, 1),
        (Model::Ltp, 3),
    ] {
        assert_eq!(sold(model, &mut script).fill_price, price, "{model:?}");
    }
}

#[test]
fn on_candles_every_option_sale_floors_at_5_paise_and_no_future_or_equity_sale_does() {
    let candle = Model::Candle { slippage_paise: 50 };
    let floored: Vec<InstrumentKind> = InstrumentKind::ALL
        .into_iter()
        .filter(|kind| candle.sale_floor(Side::Sell, *kind, Some(30)).is_some())
        .collect();
    assert_eq!(floored, [InstrumentKind::IndexOption]);
    for kind in InstrumentKind::ALL {
        assert_eq!(candle.sale_floor(Side::Buy, kind, Some(30)), None);
        assert_eq!(Model::Ltp.sale_floor(Side::Sell, kind, Some(30)), None);
    }
    assert_eq!(
        candle.sale_floor(Side::Sell, InstrumentKind::IndexOption, Some(30)),
        Some(OPTION_MINIMUM_PAISE)
    );
    assert_eq!(
        candle.sale_floor(Side::Sell, InstrumentKind::IndexOption, Some(3)),
        Some(3)
    );
    assert!(
        InstrumentKind::ALL
            .into_iter()
            .all(|kind| kind.is_option() == (kind == InstrumentKind::IndexOption))
    );
}

#[test]
fn with_the_decision_price_unknown_each_model_waits_for_the_next_known_one() {
    for (model, ltp, bid, price) in [
        (Model::SAME_TOUCH, 10_170, 0, 10_100),
        (Model::Ltp, 0, 10_150, 10_120),
    ] {
        let mut script = Script::default();
        script.quote(CE, OPEN, ltp, bid, 10_190);
        script.quote(CE, OPEN + 1, 0, 0, 10_180);
        script.quote(CE, OPEN + 2, 10_120, 10_100, 10_140);
        let mut sim = sim(model);
        script.at_now(OPEN);
        sim.decide(&script, OPEN, order(CE, 0, Side::Sell, FillReason::Entry))
            .unwrap();
        for now in OPEN + 1..=OPEN + 2 {
            script.at_now(now);
            sim.fill_pending(&script, now);
        }
        let fill = &sim.close_day().fills[0];
        assert_eq!(
            (fill.ts, fill.fill_price, fill.fill_delay_seconds),
            (ms(OPEN + 2), price, 2),
            "{model:?}"
        );
    }
}

fn exit_at_the_close(model: Model, ask: i64) -> Fill {
    let mut script = quoted();
    script.quote(CE, CLOSE - 1, 9_000, 8_990, ask);
    let mut sim = sim(model);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(CE, 0, Side::Sell, FillReason::Entry))
        .unwrap();
    script.at_now(OPEN + 1);
    sim.fill_pending(&script, OPEN + 1);
    script.at_now(CLOSE - 1);
    sim.fill_pending(&script, CLOSE - 1);
    sim.mark(&script, CLOSE - 1);
    sim.exit(&script, CLOSE - 1, 0, FillReason::TimeExit)
        .unwrap();
    sim.close_day().fills[1].clone()
}

#[test]
fn at_the_close_an_exit_priced_at_its_decision_fills_there_and_one_unpriced_has_no_fallback() {
    let priced = exit_at_the_close(Model::SAME_TOUCH, 9_010);
    assert_eq!((priced.fill_price, priced.ts), (9_010, ms(CLOSE - 1)));
    assert!(!priced.filled_at_decision_touch && !priced.unfilled_at_close);
    let unknown = exit_at_the_close(Model::SAME_TOUCH, 0);
    assert!(unknown.unfilled_at_close && !unknown.filled_at_decision_touch);
    assert_eq!(unknown.fill_price, 9_000);
    let at_ltp = exit_at_the_close(Model::Ltp, 0);
    assert_eq!(
        (at_ltp.fill_price, at_ltp.unfilled_at_close),
        (9_000, false)
    );
    assert!(!at_ltp.filled_at_decision_touch);
    let next = exit_at_the_close(Model::NEXT_TOUCH, 9_010);
    assert!(next.filled_at_decision_touch);
    assert_eq!(next.fill_price, 9_010);
}
