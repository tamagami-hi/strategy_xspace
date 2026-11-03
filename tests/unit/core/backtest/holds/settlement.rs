use super::support::*;
use crate::backtest::support::Bench;
use crate::results::fills::FillReason;
use serde_json::json;
use time::macros::{date, time};

fn through_expiry(buy: bool) -> crate::spec::document::Document {
    document(
        json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "15:50:00" }),
        |doc| {
            doc["session"]["end"] = json!("16:00:00");
            if buy {
                doc["legs"][0]["action"] = json!("buy");
            }
        },
    )
}

#[test]
fn a_carried_option_settles_once_at_its_expiry_close_without_future_spot_leakage() {
    let out = simulate("expiry", &through_expiry(false), NEXT, LAST);
    assert_eq!(out.fills.len(), 2);
    let exit = &out.fills[1];
    assert_eq!(exit.reason, FillReason::Expiry);
    assert_eq!(exit.ts, ms(LAST, time!(15:40)));
    assert_eq!(exit.fill_price, 20_000);
    assert!(exit.settlement_approximate);
    assert_eq!(exit.charges.total(), Some(0));
    assert_eq!(gross(&out), [Some(65_000), Some(-715_000)]);
    assert_eq!(out.trades[0].gross_pnl, Some(-650_000));
    assert_eq!(
        out.events
            .iter()
            .filter(|event| event.kind == "settlement")
            .count(),
        1
    );
    assert_eq!(out.equity.last().unwrap().equity, -650_000);
}

#[test]
fn an_overnight_long_itm_exercise_charges_intrinsic_and_keeps_known_pnl() {
    let mut bench = Bench::holds("expiry");
    for charge in &mut bench.charges {
        if charge.component == crate::tables::ChargeComponent::SttOnExercise {
            charge.rate_ppb = 1_500_000;
        }
    }
    let out = bench.simulate(
        &through_expiry(true),
        crate::backtest::support::fields(NEXT, LAST),
        None,
    );
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[1].reason, FillReason::Expiry);
    assert_eq!(
        out.fills[1].charges.stt_on_exercise,
        Some(1_950_000_000_000)
    );
    assert_eq!(out.days[1].charges, Some(1_950));
    assert_eq!(out.days[1].net_pnl, Some(713_050));
    assert!(out.unknown_charges.is_empty());
}

#[test]
fn a_fractional_proxy_at_the_expiring_session_close_rounds_without_losing_coverage() {
    let mut bench = Bench::holds("fractional");
    for session in &mut bench.sessions {
        session.expiring_index_close = Some(time!(15:30));
    }
    let out = bench.simulate(
        &through_expiry(false),
        crate::backtest::support::fields(date!(2026 - 12 - 07), date!(2026 - 12 - 08)),
        None,
    );
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.trades[0].exit_reason, FillReason::Expiry);
    assert_eq!(out.trades[0].exit_price, Some(2));
    assert_eq!(out.days[1].gross_pnl, Some(584_870));
    let event = out
        .events
        .iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    let detail: serde_json::Value = serde_json::from_str(&event.detail).unwrap();
    assert!(detail["unknown"].is_null());
    assert_eq!(detail["sum_paise"], "5000003");
    assert_eq!(detail["captured_seconds"], 2);
}
