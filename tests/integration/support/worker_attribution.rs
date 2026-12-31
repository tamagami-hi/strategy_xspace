use ssp_core::exposure::held_on::row::HeldOnRow;
use ssp_core::exposure::rows::{
    AttributionRecord, AttributionRow, BY_THE_CALENDAR, BookRow, CONVENTION, DAY_END, FILL,
    RateRead,
};
use time::macros::date;

pub fn days() -> Vec<AttributionRow> {
    let known = AttributionRow {
        date: date!(2026 - 10 - 29),
        gross_pnl: Some(-253_500),
        delta: Some(-286_628),
        gamma: Some(-146_252),
        theta: Some(106_581),
        vega: Some(77_356),
        execution: Some(-3_575),
        residual: Some(-982),
        unread: Some(0),
        pct_slippage: None,
        charges: Some(14_100),
        net_pnl: Some(-267_600),
        reads: 119,
        reads_unknown: 1,
        longest_step_seconds: 600,
        risk_free_rate_id: Some(7),
        unknown: None,
    };
    let unknown = AttributionRow {
        date: date!(2026 - 10 - 30),
        gross_pnl: Some(120_000),
        delta: None,
        gamma: None,
        theta: None,
        vega: None,
        execution: None,
        residual: None,
        unread: None,
        pct_slippage: None,
        charges: Some(14_100),
        net_pnl: Some(105_900),
        reads: 0,
        reads_unknown: 0,
        longest_step_seconds: 0,
        risk_free_rate_id: None,
        unknown: Some("no_risk_free_rate".to_string()),
    };
    vec![known, unknown]
}

pub fn book() -> Vec<BookRow> {
    let fill = BookRow {
        ts: 1_793_245_201_000,
        date: date!(2026 - 10 - 29),
        kind: FILL.to_string(),
        fill_id: Some(1),
        open_legs: 2,
        unknown_legs: 0,
        delta: Some(-1.25),
        gamma: Some(-0.03),
        theta: Some(1_400.5),
        vega: Some(-900.25),
        forward_paise: Some(2_500_100.5),
    };
    let unread = BookRow {
        ts: 1_793_267_400_000,
        kind: DAY_END.to_string(),
        fill_id: None,
        open_legs: 1,
        unknown_legs: 1,
        delta: None,
        gamma: None,
        theta: None,
        vega: None,
        forward_paise: None,
        ..fill.clone()
    };
    vec![fill, unread]
}

pub fn record() -> AttributionRecord {
    AttributionRecord {
        view: "base".to_string(),
        step_seconds: 300,
        convention: CONVENTION.to_string(),
        time_basis: BY_THE_CALENDAR.to_string(),
        days_held: 2,
        days_read: 1,
        days_unknown: 1,
        risk_free_rates: vec![RateRead {
            id: 7,
            effective_from: date!(2026 - 01 - 01),
            rate_ppb: 52_500_000,
        }],
        ssp_core_version: "0.1.0".to_string(),
    }
}

pub fn held_on() -> Vec<HeldOnRow> {
    let read = HeldOnRow {
        date: date!(2026 - 10 - 29),
        stop_ts: 1_793_164_200_000,
        by: "ce_short".to_string(),
        on: "stop_loss".to_string(),
        trade_id: Some(1),
        held_to_ts: Some(1_793_180_101_000),
        held_to_price: Some(8_010),
        price_basis: Some("ask".to_string()),
        unknown: None,
    };
    let unread = HeldOnRow {
        date: date!(2026 - 10 - 30),
        stop_ts: 1_793_250_600_000,
        by: "pe_short".to_string(),
        on: "target".to_string(),
        trade_id: None,
        held_to_ts: None,
        held_to_price: None,
        price_basis: None,
        unknown: Some("no_stopped_trade".to_string()),
    };
    vec![read, unread]
}
