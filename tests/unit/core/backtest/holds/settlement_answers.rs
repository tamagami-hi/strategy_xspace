use super::support::*;
use crate::adjust::view::{Run, Stored, adjust};
use crate::backtest::support::{Bench, fields};
use crate::costs::charges::Tables;
use crate::costs::units::NANO;
use crate::results::daily::DailyRow;
use crate::results::events::Event;
use crate::results::fills::{Fill, FillReason};
use crate::results::settings::{Settings, SlippageScope};
use crate::results::table::read_table;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::tables::ChargeComponent;
use serde_json::json;
use time::macros::{date, time};

fn held(buy: bool) -> crate::spec::document::Document {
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
fn sim6_a_saved_held_exercise_and_adjustments_keep_the_expiry_rate_and_intrinsic_charge() {
    let mut bench = Bench::holds("expiry");
    bench.plan = false;
    let mut changed = bench
        .charges
        .iter()
        .find(|row| {
            row.component == ChargeComponent::SttOnExercise
                && row.effective_from == date!(2026 - 04 - 01)
        })
        .unwrap()
        .clone();
    changed.id = 207;
    changed.effective_from = LAST;
    changed.rate_ppb = 2_000_000;
    changed.verified = true;
    bench.charges.push(changed);
    let (folder, result) = bench.run(&held(true), fields(NEXT, LAST));
    assert!(result.is_ok(), "{result:?}");
    let summary = result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join("fills.parquet")).unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join("trades.parquet")).unwrap();
    let days: Vec<DailyRow> = read_table(&folder.path().join("daily.parquet")).unwrap();
    let base: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    assert_eq!(fills.len(), 2);
    assert_eq!((fills[0].fill_price, fills[1].fill_price), (10_020, 20_000));
    assert_eq!(fills[1].charges.stt_on_exercise, Some(2_600 * NANO));
    assert_eq!(fills[1].charges.stt, Some(0));
    assert_eq!(fills[1].charges.brokerage, Some(0));
    assert_eq!(fills[1].reason, FillReason::Expiry);
    assert_eq!(fills[1].ts, ms(LAST, time!(15:40)));
    assert!(fills[1].settlement_approximate);
    assert!(summary.rows.charges.contains(&207));
    assert_eq!(trades[0].gross_pnl, Some(648_700));
    assert_eq!(
        days.iter().map(|day| day.net_pnl).collect::<Vec<_>>(),
        [Some(-66_300), Some(712_400)]
    );
    assert_eq!(
        base.iter().map(|day| day.day.net_pnl).collect::<Vec<_>>(),
        [Some(-66_300), Some(712_400)]
    );
    let context = Run {
        tables: Tables {
            charges: &bench.charges,
            plan: None,
        },
        ..crate::adjust::support::run(false)
    };
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &[],
    };
    for scope in [
        SlippageScope::ExitOnly,
        SlippageScope::EveryFill,
        SlippageScope::EntryOnly,
    ] {
        let view = adjust(
            &stored,
            &Settings {
                slippage_pct_ppb: Some(50_000_000),
                slippage_scope: scope,
                ..Settings::default()
            },
            &context,
        );
        assert_eq!(view.trades[0].trade.exit_price, Some(20_000));
        assert_eq!(view.days[1].day.charges, Some(2_600));
        assert_eq!(view.days[1].day.net_pnl, Some(712_400));
        assert_eq!(
            view.days[0].pct_slippage,
            Some(if scope == SlippageScope::ExitOnly {
                0
            } else {
                (10_525 - 10_020) * 65
            })
        );
    }
    let again: Vec<Fill> = read_table(&folder.path().join("fills.parquet")).unwrap();
    assert_eq!(again, fills);
}

#[test]
fn sim7_a_saved_fractional_held_exit_keeps_the_exact_sum_count_and_expiring_close() {
    let mut bench = Bench::holds("fractional");
    bench.plan = false;
    for session in &mut bench.sessions {
        session.expiring_index_close = Some(time!(15:30));
    }
    let first = date!(2026 - 12 - 07);
    let expiry = date!(2026 - 12 - 08);
    let (folder, result) = bench.run(&held(false), fields(first, expiry));
    assert!(result.is_ok(), "{result:?}");
    let fills: Vec<Fill> = read_table(&folder.path().join("fills.parquet")).unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join("trades.parquet")).unwrap();
    let days: Vec<DailyRow> = read_table(&folder.path().join("daily.parquet")).unwrap();
    let events: Vec<Event> = read_table(&folder.path().join("events.parquet")).unwrap();
    assert_eq!(fills.len(), 2);
    assert_eq!(fills[1].fill_price, 2);
    assert_eq!(fills[1].ts, ms(expiry, time!(15:30)));
    assert_eq!(fills[1].reason, FillReason::Expiry);
    assert!(fills[1].settlement_approximate);
    assert_eq!(fills[1].charges.total(), Some(0));
    assert_eq!(trades[0].gross_pnl, Some(649_870));
    assert_eq!(
        days.iter().map(|day| day.gross_pnl).collect::<Vec<_>>(),
        [Some(65_000), Some(584_870)]
    );
    let event = events
        .iter()
        .find(|event| event.kind == "settlement")
        .unwrap();
    let detail: serde_json::Value = serde_json::from_str(&event.detail).unwrap();
    assert_eq!(detail["sum_paise"], "5000003");
    assert_eq!(detail["captured_seconds"], 2);
    assert_eq!(detail["gap_seconds"], 1_798);
    assert_eq!(detail["spot_paise"], 2_500_002);
    assert_eq!(detail["cash_paise"], 2);
    assert_eq!(detail["approximate"], true);
    assert!(detail["unknown"].is_null());
    assert_eq!(
        detail["last_captured_second"],
        ms(expiry, time!(15:29:58)) / 1_000
    );
    assert_eq!(detail["age_seconds"], 2);
    assert_eq!(
        events
            .iter()
            .filter(|event| event.kind == "settlement")
            .count(),
        1
    );
}
