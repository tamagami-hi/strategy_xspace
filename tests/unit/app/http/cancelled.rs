use super::*;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::fills::{ChargeComponents, DecisionPrices, Side};
use ssp_core::results::settings::DayOfWeek;
use ssp_core::results::table::write_table;
use ssp_core::results::trades::Trade;
use std::path::Path;
use time::macros::date;

const CANCELLED_AT: i64 = 1_793_160_010_000;

fn event(kind: &str, ts: i64, detail: &str) -> Event {
    Event {
        ts,
        date: date!(2026 - 10 - 29),
        kind: kind.to_string(),
        leg: None,
        key: None,
        detail: detail.to_string(),
    }
}

fn exit(fill_id: u32, leg: u16, decision_ts: i64, reason: FillReason) -> Fill {
    Fill {
        fill_id,
        ts: decision_ts + 1_000,
        date: date!(2026 - 10 - 29),
        decision_ts,
        key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap(),
        leg,
        side: Side::Buy,
        opens: false,
        quantity: 65,
        lots: 1,
        lot_size: 65,
        lot_size_verified: true,
        fill_price: 9_000,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: None,
        },
        spread_slippage: None,
        charges: ChargeComponents::default(),
        fill_delay_seconds: 1,
        filled_at_decision_touch: false,
        unfilled_at_close: false,
        displayed_qty: None,
        exceeded_displayed_qty: false,
        settlement_approximate: false,
        reason,
    }
}

fn closed_by(trade_id: u32, leg: u16, exit_fill_id: u32) -> ViewTrade {
    ViewTrade {
        trade: Trade {
            trade_id,
            leg,
            key: InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:2420000:CE").unwrap(),
            underlying: "NIFTY".to_string(),
            option_type: None,
            strike: None,
            expiry: None,
            dte: None,
            entry_ts: CANCELLED_AT - 10_000,
            exit_ts: Some(CANCELLED_AT + 1_000),
            entry_date: date!(2026 - 10 - 29),
            weekday: DayOfWeek::Thu,
            side: Side::Sell,
            quantity: 65,
            entry_price: 10_000,
            exit_price: Some(9_000),
            gross_pnl: Some(65_000),
            spread_slippage: None,
            charges: None,
            net_pnl: None,
            mae: 0,
            mfe: 0,
            holding_seconds: Some(11),
            exit_reason: FillReason::Signal,
            re_entry_count: 0,
            entry_fill_id: exit_fill_id - 1,
            exit_fill_id: Some(exit_fill_id),
            vix_entry: None,
        },
        pct_slippage: None,
    }
}

fn cancelled() -> Cancelled {
    Cancelled::of(&[
        event("entry_cancelled", CANCELLED_AT, r#"{"closed_legs":[1]}"#),
        event("re_entry", CANCELLED_AT, r#"{"closed_legs":[0]}"#),
    ])
}

#[test]
fn a_signal_exit_an_entry_cancel_closed_reads_as_entry_cancelled() {
    let mut fills = vec![
        exit(2, 1, CANCELLED_AT, FillReason::Signal),
        exit(4, 0, CANCELLED_AT, FillReason::Signal),
        exit(6, 1, CANCELLED_AT + 60_000, FillReason::Signal),
        exit(8, 1, CANCELLED_AT, FillReason::TimeExit),
    ];
    let mut trades = vec![closed_by(1, 1, 2), closed_by(2, 0, 4), closed_by(3, 1, 6)];
    let overlay = cancelled();
    overlay.on_trades(&mut trades, &fills);
    overlay.on_fills(&mut fills);
    let reasons: Vec<FillReason> = fills.iter().map(|fill| fill.reason).collect();
    assert_eq!(
        reasons,
        [
            FillReason::EntryCancelled,
            FillReason::Signal,
            FillReason::Signal,
            FillReason::TimeExit
        ]
    );
    let exits: Vec<FillReason> = trades.iter().map(|t| t.trade.exit_reason).collect();
    assert_eq!(
        exits,
        [
            FillReason::EntryCancelled,
            FillReason::Signal,
            FillReason::Signal
        ]
    );
}

#[test]
fn a_run_with_no_cancel_event_changes_nothing() {
    assert_eq!(Cancelled::of(&[]), Cancelled::default());
    let mut fills = vec![exit(2, 1, CANCELLED_AT, FillReason::Signal)];
    Cancelled::default().on_fills(&mut fills);
    assert_eq!(fills[0].reason, FillReason::Signal);
}

fn trial_in(folder: &Path) -> Opened {
    Opened {
        folder: folder.to_path_buf(),
        view: None,
        trial: true,
    }
}

#[test]
fn a_trial_that_keeps_its_events_reads_their_cancels_and_one_without_reads_none() {
    let cancel = event("entry_cancelled", CANCELLED_AT, r#"{"closed_legs":[1]}"#);
    let kept = tempfile::tempdir().unwrap();
    write_table(
        &kept.path().join(EVENTS_FILE),
        std::slice::from_ref(&cancel),
    )
    .unwrap();
    let read = Cancelled::read(&trial_in(kept.path())).unwrap();
    assert_eq!(read, Cancelled::of(&[cancel]));
    let bare = tempfile::tempdir().unwrap();
    let read = Cancelled::read(&trial_in(bare.path())).unwrap();
    assert_eq!(read, Cancelled::default());
}
