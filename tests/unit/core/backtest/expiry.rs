use crate::adjust::support::run;
use crate::adjust::view::{Stored, adjust};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::day::{DayRun, DaySetup, Start};
use crate::backtest::input::AdminRows;
use crate::backtest::support::{Bench, edited};
use crate::backtest::vix::VixDay;
use crate::clock::unix_second;
use crate::results::fills::FillReason;
use crate::results::settings::{Settings, SlippageScope};
use crate::sim::fill::Model;
use crate::spec::series::column_of;
use crate::spec::series::columns;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};

#[test]
fn the_stepper_settles_only_at_the_expiry_close_and_adjustments_leave_that_exit_alone() {
    let date = date!(2026 - 10 - 20);
    let bench = Bench::examples();
    let document = edited(|json| {
        json["session"]["end"] = "15:45:00".into();
        json["timing"]["exit_time"] = "15:40:00".into();
        json["legs"] = serde_json::json!([json["legs"][1].clone()]);
        json["legs"][0]["risk"]["stop_loss"] = serde_json::Value::Null;
        json["legs"][0]["reentry"] = serde_json::Value::Null;
        json["overall_risk"]["stop_loss"] = serde_json::Value::Null;
    });
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let day = Arc::new(
        DayColumns::open(
            &bench.archive,
            Underlying::from_name("NIFTY").unwrap(),
            date,
            &wanted,
        )
        .unwrap(),
    );
    let setup = DaySetup {
        document: &document,
        registry: &bench.registry,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &[],
            ticks: &[],
        },
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
        pricing: None,
        ticks: None,
    };
    let stop = AtomicBool::new(false);
    let open = || {
        DayRun::open(
            &setup,
            Arc::clone(&day),
            VixDay::of(Some(Arc::clone(&day))),
            Start::DAY,
        )
        .unwrap()
    };
    let close = unix_second(date, time!(15:40));
    let mut stepped = open();
    stepped.step_to(close - 1, &stop).unwrap();
    assert_eq!(stepped.state().positions.len(), 1);
    stepped.take_new();
    stepped.step_to(close, &stop).unwrap();
    assert!(stepped.state().positions.is_empty());
    let news = stepped.take_new();
    assert_eq!(news.fills.len(), 1);
    assert_eq!(news.fills[0].reason, FillReason::Expiry);
    assert_eq!(news.fills[0].fill_price, 100);
    assert_eq!(news.fills[0].charges.total(), Some(0));
    stepped.step_to(close + 1, &stop).unwrap();
    assert!(stepped.take_new().fills.is_empty());
    let result = stepped.finish(&stop).unwrap();
    assert_eq!(result, open().finish(&stop).unwrap());
    assert_eq!(result.row.gross_pnl, Some(629_850));
    assert_eq!(result.row.charges, Some(1_223));
    assert_eq!(result.row.net_pnl, Some(628_627));
    assert_eq!(result.equity.last().unwrap().equity, 629_850);
    assert_eq!(result.equity.last().unwrap().open_positions, 0);
    let before = result.fills.clone();
    let days = [result.row.clone()];
    let stored = Stored {
        fills: &result.fills,
        trades: &result.trades,
        days: &days,
        path: &[],
    };
    let exit_only = Settings {
        slippage_pct_ppb: Some(50_000_000),
        slippage_scope: SlippageScope::ExitOnly,
        ..Settings::default()
    };
    let view = adjust(&stored, &exit_only, &run(false));
    assert_eq!(view.days[0].day.net_pnl, result.row.net_pnl);
    assert_eq!(view.days[0].pct_slippage, Some(0));
    assert_eq!(view.trades[0].trade.exit_price, Some(100));
    let every = Settings {
        slippage_scope: SlippageScope::EveryFill,
        ..exit_only
    };
    let view = adjust(&stored, &every, &run(false));
    assert_eq!(view.days[0].pct_slippage, Some((9_790 - 9_300) * 65));
    assert_eq!(view.days[0].day.charges, Some(1_161));
    assert_eq!(view.days[0].day.net_pnl, Some(596_839));
    assert_eq!(view.trades[0].trade.exit_price, Some(100));
    assert_eq!(view.trades[0].trade.entry_price, 9_790);
    assert_eq!(view.trades[0].trade.exit_reason, FillReason::Expiry);
    assert_eq!(result.fills, before);
}

#[test]
fn the_run_path_charges_a_long_itm_put_on_the_operator_s_intrinsic_basis() {
    let date = date!(2026 - 10 - 20);
    let bench = Bench::examples();
    let document = edited(|json| {
        json["session"]["end"] = "15:45:00".into();
        json["timing"]["exit_time"] = "15:40:00".into();
        json["legs"] = serde_json::json!([json["legs"][1].clone()]);
        json["legs"][0]["action"] = "buy".into();
        json["legs"][0]["risk"]["stop_loss"] = serde_json::Value::Null;
        json["legs"][0]["reentry"] = serde_json::Value::Null;
        json["overall_risk"]["stop_loss"] = serde_json::Value::Null;
    });
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let day = Arc::new(
        DayColumns::open(
            &bench.archive,
            Underlying::from_name("NIFTY").unwrap(),
            date,
            &wanted,
        )
        .unwrap(),
    );
    let setup = DaySetup {
        document: &document,
        registry: &bench.registry,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &[],
            ticks: &[],
        },
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
        pricing: None,
        ticks: None,
    };
    let outcome = DayRun::open(&setup, Arc::clone(&day), VixDay::of(Some(day)), Start::DAY)
        .unwrap()
        .finish(&AtomicBool::new(false))
        .unwrap();
    assert_eq!(outcome.trades[0].exit_reason, FillReason::Expiry);
    assert_eq!(
        outcome.fills[1].charges.stt_on_exercise,
        Some(9_750_000_000)
    );
    assert_eq!(outcome.row.gross_pnl, Some(-632_450));
    assert_eq!(outcome.row.charges, Some(298));
    assert_eq!(outcome.row.net_pnl, Some(-632_748));
    assert!(outcome.unknown_charges.is_empty());
}

#[test]
fn a_sensex_expiry_uses_bse_s_close_when_nse_s_close_differs() {
    let date = date!(2026 - 10 - 29);
    let mut bench = Bench::archive();
    for row in &mut bench.sessions {
        if row.exchange == crate::exchange::Exchange::Bse {
            row.close = time!(15:35);
        }
    }
    let document = edited(|json| {
        json["underlying"]["name"] = "SENSEX".into();
        json["session"]["end"] = "16:00:00".into();
        json["timing"]["entry"]["at"] = "09:15:00".into();
        json["timing"]["exit_time"] = "16:00:00".into();
        json["legs"] = serde_json::json!([json["legs"][0].clone()]);
        json["legs"][0]["risk"]["stop_loss"] = serde_json::Value::Null;
        json["legs"][0]["reentry"] = serde_json::Value::Null;
        json["overall_risk"]["stop_loss"] = serde_json::Value::Null;
    });
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let day = Arc::new(
        DayColumns::open(
            &bench.archive,
            Underlying::from_name("SENSEX").unwrap(),
            date,
            &wanted,
        )
        .unwrap(),
    );
    let setup = DaySetup {
        document: &document,
        registry: &bench.registry,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &[],
            ticks: &[],
        },
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
        pricing: None,
        ticks: None,
    };
    let mut replay = DayRun::open(&setup, Arc::clone(&day), VixDay::of(None), Start::DAY).unwrap();
    let stop = AtomicBool::new(false);
    let close = unix_second(date, time!(15:35));
    replay.step_to(close - 1, &stop).unwrap();
    assert_eq!(replay.state().positions.len(), 1);
    replay.take_new();
    replay.step_to(close, &stop).unwrap();
    let news = replay.take_new();
    assert_eq!(news.fills.len(), 1);
    assert_eq!(news.fills[0].ts, (close * 1_000) as i64);
    assert_eq!(news.fills[0].fill_price, 4_503);
    assert_eq!(news.fills[0].reason, FillReason::Expiry);
    assert_eq!(news.fills[0].lot_size, 20);
    assert_eq!(news.fills[0].charges.stt_on_exercise, Some(0));
    let outcome = replay.finish(&stop).unwrap();
    assert_eq!(
        outcome.rows.sessions,
        std::collections::BTreeSet::from([22])
    );
}
