use super::*;
use crate::costs::charges::{Trade as Charge, charge};
use crate::costs::support::{tables, trade};
use crate::results::fills::Side;
use crate::sim::support::{CLOSE, OPEN, Script, ce, context, order, pe};
use crate::tables::InstrumentKind;

fn sim() -> Sim<'static> {
    Sim::new(context(), "NIFTY", 1, 1)
}

fn short_ce(script: &mut Script, sim: &mut Sim<'static>) {
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.at_now(OPEN);
    sim.decide(
        &*script,
        OPEN,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    script.at_now(OPEN + 1);
    sim.fill_pending(&*script, OPEN + 1);
}

#[test]
fn a_decision_at_t_fills_at_the_touch_of_t_plus_1_and_never_at_t() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    sim.fill_pending(&script, OPEN);
    assert!(sim.has_pending(0));
    script.at_now(OPEN + 1);
    sim.fill_pending(&script, OPEN + 1);
    assert!(sim.is_open(0));
    let day = sim.close_day();
    let fill = &day.fills[0];
    assert_eq!(
        (fill.ts, fill.decision_ts),
        (((OPEN + 1) * 1000) as i64, (OPEN * 1000) as i64)
    );
    assert_eq!(fill.fill_price, 10_140);
    assert_eq!(fill.decision.ltp, Some(10_170));
    assert_eq!(fill.decision.bid, Some(10_150));
    assert_eq!(fill.decision.ask, Some(10_190));
    assert_eq!(fill.spread_slippage, Some(1_950));
    assert_eq!(fill.fill_delay_seconds, 0);
    assert_eq!(fill.displayed_qty, Some(1_800));
    assert!(!fill.exceeded_displayed_qty);
    assert!(fill.opens);
    assert_eq!((fill.quantity, fill.lots, fill.lot_size), (65, 1, 65));
}

#[test]
fn across_a_gap_and_an_unknown_touch_the_order_waits_and_says_how_long() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 0, 10_180);
    script.quote(ce(), OPEN + 3, 10_120, 10_100, 10_140);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    for now in OPEN + 1..=OPEN + 3 {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 1);
    assert_eq!(day.fills[0].fill_price, 10_100);
    assert_eq!(day.fills[0].ts, ((OPEN + 3) * 1000) as i64);
    assert_eq!(day.fills[0].fill_delay_seconds, 2);
}

#[test]
fn a_buy_fills_at_the_ask_and_a_large_one_is_flagged_past_the_displayed_quantity() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.at_now(OPEN);
    let mut big = order(ce(), 0, Side::Buy, FillReason::Entry);
    big.lots = 28;
    sim.decide(&script, OPEN, big).unwrap();
    script.at_now(OPEN + 1);
    sim.fill_pending(&script, OPEN + 1);
    let fill = &sim.close_day().fills[0];
    assert_eq!(fill.fill_price, 10_180);
    assert_eq!(fill.spread_slippage, Some(10 * 1_820));
    assert_eq!(fill.quantity, 1_820);
    assert!(fill.exceeded_displayed_qty);
}

#[test]
fn a_leg_has_at_most_one_pending_order_and_is_not_open_while_its_exit_waits() {
    let mut script = Script::default();
    let mut sim = sim();
    script.at_now(OPEN);
    assert_eq!(
        sim.exit(&script, OPEN, 0, FillReason::StopLoss),
        Err(Refusal::NotOpen)
    );
    short_ce(&mut script, &mut sim);
    let again = sim.decide(
        &script,
        OPEN + 1,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    );
    assert_eq!(again, Err(Refusal::WrongSide));
    assert!(sim.is_open(0));
    sim.exit(&script, OPEN + 1, 0, FillReason::StopLoss)
        .unwrap();
    assert!(!sim.is_open(0));
    assert_eq!(
        sim.exit(&script, OPEN + 1, 0, FillReason::OverallSl),
        Err(Refusal::Pending)
    );
    assert_eq!(sim.square_off(&script, OPEN + 1, FillReason::TimeExit), 0);
    let mut double = order(ce(), 0, Side::Buy, FillReason::Entry);
    double.lots = 2;
    let mut other = sim_with_short(&mut Script::default());
    assert_eq!(
        other.decide(&Script::default(), OPEN + 1, double),
        Err(Refusal::WrongQuantity)
    );
    other
        .decide(
            &Script::default(),
            OPEN + 1,
            order(pe(), 1, Side::Sell, FillReason::Entry),
        )
        .unwrap();
}

#[test]
fn the_same_day_gives_byte_identical_result_files() {
    use crate::results::table::write_table;
    let run = || {
        let mut script = Script::default();
        let mut sim = sim();
        short_ce(&mut script, &mut sim);
        script.quote(ce(), OPEN + 10, 12_680, 12_660, 12_700);
        script.quote(ce(), OPEN + 11, 12_690, 12_670, 12_710);
        script.at_now(OPEN + 10);
        sim.exit(&script, OPEN + 10, 0, FillReason::StopLoss)
            .unwrap();
        script.at_now(OPEN + 11);
        sim.fill_pending(&script, OPEN + 11);
        sim.close_day()
    };
    let folder = tempfile::tempdir().unwrap();
    let mut written = Vec::new();
    for (name, day) in [("a", run()), ("b", run())] {
        let fills = folder.path().join(format!("{name}-fills.parquet"));
        let trades = folder.path().join(format!("{name}-trades.parquet"));
        let events = folder.path().join(format!("{name}-events.parquet"));
        write_table(&fills, &day.fills).unwrap();
        write_table(&trades, &day.trades).unwrap();
        write_table(&events, &day.events).unwrap();
        written.push([fills, trades, events].map(|path| std::fs::read(path).unwrap()));
    }
    assert_eq!(written[0], written[1]);
    assert!(written[0].iter().all(|bytes| !bytes.is_empty()));
}

fn sim_with_short(script: &mut Script) -> Sim<'static> {
    let mut sim = sim();
    short_ce(script, &mut sim);
    sim
}

#[test]
fn a_round_trip_books_its_p_and_l_slippage_and_charges_in_paise() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    script.quote(ce(), OPEN + 10, 12_680, 12_660, 12_700);
    script.quote(ce(), OPEN + 11, 12_690, 12_670, 12_710);
    script.at_now(OPEN + 10);
    sim.exit(&script, OPEN + 10, 0, FillReason::StopLoss)
        .unwrap();
    script.at_now(OPEN + 11);
    sim.fill_pending(&script, OPEN + 11);
    let day = sim.close_day();
    let trade = &day.trades[0];
    assert_eq!(trade.gross_pnl, Some((10_140 - 12_710) * 65));
    assert_eq!(trade.spread_slippage, Some(1_950 + 1_950));
    assert_eq!(trade.holding_seconds, Some(10));
    assert_eq!(trade.exit_reason, FillReason::StopLoss);
    assert_eq!((trade.entry_fill_id, trade.exit_fill_id), (1, Some(2)));
    assert_eq!(trade.dte, Some(5));
    assert_eq!(trade.vix_entry, Some(1_525));
    let charged = |side, paise| {
        let fill = Charge {
            date: context().date,
            exchange: context().exchange,
            kind: InstrumentKind::IndexOption,
            side,
            price_nano: i128::from(paise) * 1_000_000_000,
            quantity: 65,
        };
        charge(&tables(true), &fill)
    };
    let (entry, exit) = (charged(Side::Sell, 10_140), charged(Side::Buy, 12_710));
    let charges = entry.components.total().unwrap() + exit.components.total().unwrap();
    assert_eq!(trade.charges, Some(charges));
    assert_eq!(trade.net_pnl, Some(-167_050 * 1_000_000_000 - charges));
    let exact = entry.exact_e27.unwrap() + exit.exact_e27.unwrap();
    let day_charges =
        (exact + 999_999_999_999_999_999_999_999_999) / 1_000_000_000_000_000_000_000_000_000;
    assert_eq!(day.totals.charges, Some(day_charges as i64));
    assert_eq!(day.totals.gross_pnl, Some(-167_050));
    assert_eq!(day.totals.net_pnl, Some(-167_050 - day_charges as i64));
    assert_eq!(day.totals.spread_slippage, Some(3_900));
    assert_eq!(day.totals.trades, 1);
    assert!(day.totals.unverified_rates);
    assert_eq!(day.totals.first_entry_ts, Some((OPEN * 1000) as i64));
}

#[test]
fn an_exit_with_no_later_touch_before_the_close_fills_at_its_decision_touch() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    script.quote(ce(), CLOSE - 2, 11_990, 11_980, 12_000);
    script.quote(ce(), CLOSE, 11_900, 11_890, 11_910);
    script.at_now(CLOSE - 2);
    sim.exit(&script, CLOSE - 2, 0, FillReason::TimeExit)
        .unwrap();
    script.at_now(CLOSE);
    sim.fill_pending(&script, CLOSE);
    let day = sim.close_day();
    let exit = &day.fills[1];
    assert_eq!(exit.fill_price, 12_000);
    assert!(exit.filled_at_decision_touch);
    assert_eq!(exit.ts, ((CLOSE - 2) * 1000) as i64);
    assert!(
        day.events
            .iter()
            .any(|event| event.kind == "filled_at_decision_touch")
    );
}

#[test]
fn an_exit_with_no_touch_at_all_is_priced_and_charged_at_the_last_ltp_after_its_decision() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    script.quote(ce(), CLOSE - 2, 11_990, 0, 0);
    script.quote(ce(), CLOSE - 1, 11_900, 0, 0);
    script.at_now(CLOSE - 2);
    sim.exit(&script, CLOSE - 2, 0, FillReason::TimeExit)
        .unwrap();
    script.at_now(CLOSE - 1);
    sim.fill_pending(&script, CLOSE - 1);
    sim.mark(&script, CLOSE - 1);
    let day = sim.close_day();
    let exit = &day.fills[1];
    assert!(exit.unfilled_at_close);
    assert_eq!(exit.fill_price, 11_900);
    let gross = (10_140 - 11_900) * 65;
    assert_eq!(day.trades[0].gross_pnl, Some(gross));
    let (date, on) = (context().date, context().exchange);
    let bought = trade(date, on, InstrumentKind::IndexOption, Side::Buy, 11_900, 65);
    assert_eq!(exit.charges, charge(&context().tables, &bought).components);
    let charges = day.totals.charges.unwrap();
    assert_eq!(day.totals.net_pnl, Some(gross - charges));
    let said = day
        .events
        .iter()
        .find(|event| event.kind == "priced_at_last_trade");
    let detail: serde_json::Value = serde_json::from_str(&said.unwrap().detail).unwrap();
    let traded_ts = (CLOSE - 1) * 1000;
    assert_eq!(
        detail,
        json!({ "price_paise": 11_900, "traded_ts": traded_ts })
    );
}

#[test]
fn an_exit_with_no_price_after_its_decision_leaves_the_day_s_p_and_l_unknown() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    script.at_now(CLOSE - 2);
    sim.exit(&script, CLOSE - 2, 0, FillReason::TimeExit)
        .unwrap();
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 1);
    assert_eq!(day.trades[0].exit_price, None);
    assert_eq!(day.trades[0].gross_pnl, None);
    assert_eq!(day.totals.gross_pnl, None);
}

#[test]
fn nothing_fills_at_or_after_the_close_and_an_entry_left_waiting_is_dropped() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(pe(), CLOSE - 1, 9_000, 8_990, 9_010);
    script.quote(pe(), CLOSE, 9_000, 8_990, 9_010);
    script.at_now(CLOSE - 1);
    sim.decide(
        &script,
        CLOSE - 1,
        order(pe(), 1, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    script.at_now(CLOSE);
    sim.fill_pending(&script, CLOSE);
    let day = sim.close_day();
    assert!(day.fills.is_empty());
    assert!(
        day.events
            .iter()
            .any(|event| event.kind == "entry_unfilled")
    );
}

#[test]
fn square_off_exits_every_open_leg_once() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    script.quote(pe(), OPEN + 1, 9_700, 9_685, 9_715);
    script.quote(pe(), OPEN + 2, 9_700, 9_685, 9_715);
    sim.decide(
        &script,
        OPEN + 1,
        order(pe(), 1, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    script.at_now(OPEN + 2);
    sim.fill_pending(&script, OPEN + 2);
    script.quote(ce(), OPEN + 50, 9_000, 8_990, 9_010);
    script.quote(pe(), OPEN + 50, 8_000, 7_990, 8_010);
    script.quote(ce(), OPEN + 51, 9_000, 8_990, 9_010);
    script.quote(pe(), OPEN + 51, 8_000, 7_990, 8_010);
    script.at_now(OPEN + 50);
    assert_eq!(sim.square_off(&script, OPEN + 50, FillReason::TimeExit), 2);
    assert_eq!(sim.square_off(&script, OPEN + 50, FillReason::TimeExit), 0);
    script.at_now(OPEN + 51);
    sim.fill_pending(&script, OPEN + 51);
    let day = sim.close_day();
    let gross: Vec<Option<i64>> = day.trades.iter().map(|trade| trade.gross_pnl).collect();
    assert_eq!(
        gross,
        [Some((10_140 - 9_010) * 65), Some((9_685 - 8_010) * 65)]
    );
}

#[test]
fn marks_follow_the_ltp_for_adverse_and_favourable_excursions_and_the_day_s_extremes() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    let path = [
        (OPEN + 2, 10_100),
        (OPEN + 3, 10_300),
        (OPEN + 4, 0),
        (OPEN + 5, 10_000),
    ];
    let mut unrealised = Vec::new();
    for (second, ltp) in path {
        script.quote(ce(), second, ltp, ltp - 10, ltp + 10);
        script.at_now(second);
        unrealised.push(sim.mark(&script, second).unrealised);
    }
    assert_eq!(
        unrealised,
        [Some(2_600), Some(-10_400), Some(-10_400), Some(9_100)]
    );
    let position = sim.position(0).unwrap();
    assert_eq!((position.mae, position.mfe), (-10_400, 9_100));
    let day = sim.close_day();
    assert_eq!(day.totals.max_open_profit, 9_100);
    assert_eq!(day.totals.max_profit_ts, Some(((OPEN + 5) * 1000) as i64));
    assert_eq!(day.totals.max_open_loss, -10_400);
    assert_eq!(day.totals.max_loss_ts, Some(((OPEN + 3) * 1000) as i64));
}

#[test]
fn an_untraded_ltp_marks_nothing_so_the_excursions_wait_for_a_trade() {
    let mut script = Script::default();
    let mut sim = sim();
    short_ce(&mut script, &mut sim);
    let mut unrealised = Vec::new();
    for (second, ltp, volume) in [(OPEN + 2, 15_000, 0), (OPEN + 3, 10_300, 4)] {
        script.quote(ce(), second, ltp, ltp - 10, ltp + 10);
        script.trading(ce(), second, 1, volume);
        script.at_now(second);
        unrealised.push(sim.mark(&script, second).unrealised);
    }
    assert_eq!(unrealised, [None, Some(-10_400)]);
    let position = sim.position(0).unwrap();
    assert_eq!((position.mae, position.mfe), (-10_400, 0));
}
