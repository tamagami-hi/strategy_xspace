use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{named, one_frame_day};
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE, number, reference, side_of, six_day_cases};
use crate::registry::table::Registry;
use crate::tables::Segment;
use crate::view::View;
use serde_json::Value;
use std::sync::Arc;
use time::macros::{date, time};

const SPOT: i64 = 2_455_000;

fn closes_frame(cases: &[&Value]) -> Vec<u8> {
    let strikes = [2_425_000i64, 2_455_000, 2_485_000];
    let close = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|c| c["side"] == side && (number(c, "strike") * 100.0) as i64 == strike)
            .unwrap();
        (number(case, "price") * 100.0).round() as i64
    };
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(SIX_DAYS_MS.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(SPOT.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in ["call", "put"] {
        for vector in 0..15 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                let value = if vector == 0 { close(side, strike) } else { 0 };
                frame.extend(value.to_le_bytes());
            }
        }
        if side == "call" {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

fn closes_day() -> (tempfile::TempDir, Arc<DayColumns>) {
    let all = reference();
    let root = one_frame_day(
        "NIFTY",
        "2026-10-28",
        "2026-11-03",
        &closes_frame(&six_day_cases(&all)),
    );
    let day = DayColumns::open(
        root.path(),
        named("NIFTY"),
        date!(2026 - 10 - 28),
        &WIRE_ORDER,
    );
    (root, Arc::new(day.unwrap()))
}

fn sessions() -> Vec<SessionRow> {
    vec![SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:40),
        expiring_index_close: None,
        effective_from: date!(2026 - 08 - 03),
        verified: false,
        on_date: None,
    }]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 3,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }]
}

#[test]
fn black76_on_candle_closes_gives_back_the_reference_volatility() {
    let (_root, day) = closes_day();
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(SIX_DAYS_MS / 1000);
    let chain = view.latest().unwrap();
    let pricing = frame_pricing_by(&chain, &rates(), &sessions(), PriceBasis::Close).unwrap();
    assert_eq!(pricing.risk_free_rate_id, 3);
    let atm = pricing.atm_iv(&chain).unwrap();
    assert!((atm - TWELVE).abs() < 5e-4, "{atm}");
    let all = reference();
    for case in six_day_cases(&all) {
        let position = chain
            .position_of((number(case, "strike") * 100.0) as i64)
            .unwrap();
        let iv = pricing.greeks(&chain, side_of(case), position).unwrap().iv;
        assert!((iv - TWELVE).abs() < 5e-4, "{iv} {case}");
    }
}

#[test]
fn the_archive_s_mids_leave_a_candle_frame_unknown() {
    let (_root, day) = closes_day();
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(SIX_DAYS_MS / 1000);
    let chain = view.latest().unwrap();
    assert_eq!(
        frame_pricing(&chain, &rates(), &sessions()),
        Err(Unknown::NoForward)
    );
}

#[test]
fn with_no_rate_in_force_a_candle_close_has_no_iv() {
    let (_root, day) = closes_day();
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(SIX_DAYS_MS / 1000);
    let chain = view.latest().unwrap();
    assert_eq!(
        frame_pricing_by(&chain, &[], &sessions(), PriceBasis::Close),
        Err(Unknown::NoRiskFreeRate)
    );
}
