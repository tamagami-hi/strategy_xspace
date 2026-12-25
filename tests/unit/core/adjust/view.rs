use super::*;
use crate::adjust::support::{SECOND_0, daily, gap, numbered, run, simulated};
use crate::costs::charges::{Trade as Charge, charge};
use crate::costs::support::tables;
use crate::costs::units::NANO;
use crate::metrics::report::EXCLUDING_BROKERAGE;
use crate::metrics::value::Value;
use crate::results::daily::DayStatus;
use crate::results::fills::Side;
use crate::results::settings::{SlippageScope, VixAt, VixFilter, VixOp};
use crate::spec::support::edited;
use time::macros::date;

const DAY: u64 = 86_400;

fn percent(ppb: i64) -> Settings {
    Settings {
        slippage_pct_ppb: Some(ppb),
        slippage_scope: SlippageScope::EveryFill,
        ..Settings::default()
    }
}

fn moved_charges(side: Side, price_nano: i128) -> i128 {
    let fill = Charge {
        date: date!(2026 - 10 - 29),
        exchange: Exchange::Nse,
        kind: InstrumentKind::IndexOption,
        side,
        price_nano,
        quantity: 65,
    };
    charge(&tables(true), &fill).components.total().unwrap()
}

#[test]
fn the_percentage_moves_no_decision_only_the_booked_prices_charges_and_net() {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(
        date!(2026 - 10 - 29),
        &day,
        Some(5),
        Some(1_500),
        Some(1_525),
    )];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    let before = day.fills.clone();
    let zero = adjust(&stored, &percent(0), &run(true));
    let five = adjust(&stored, &percent(50_000_000), &run(true));
    assert_eq!(day.fills, before);
    let decisions = |view: &Adjusted| -> Vec<String> {
        view.trades
            .iter()
            .map(|t| {
                let t = &t.trade;
                let stop = t.entry_price * 125 / 100;
                format!(
                    "{} {:?} {} {:?} {} {:?} {:?} stop {stop}",
                    t.entry_price,
                    t.exit_price,
                    t.entry_ts,
                    t.exit_ts,
                    t.entry_fill_id,
                    t.exit_fill_id,
                    t.exit_reason,
                )
            })
            .collect()
    };
    assert_eq!(decisions(&zero), decisions(&five));
    assert_eq!(decisions(&zero).len(), 1);
    assert_eq!(
        zero.trades[0].trade.gross_pnl,
        five.trades[0].trade.gross_pnl
    );
    assert_eq!(zero.trades[0].pct_slippage, Some(0));
    assert_eq!(zero.trades[0].trade.net_pnl, day.trades[0].net_pnl);
    let pct = ((10_140 - 9_630) + (13_350 - 12_710)) * 65;
    assert_eq!(five.trades[0].pct_slippage, Some(pct * NANO));
    assert_eq!(five.days[0].pct_slippage, Some(pct as i64));
    let charges = moved_charges(Side::Sell, 9_630 * NANO) + moved_charges(Side::Buy, 13_350 * NANO);
    assert_eq!(five.trades[0].trade.charges, Some(charges));
    assert_eq!(
        five.trades[0].trade.net_pnl,
        Some(-167_050 * NANO - pct * NANO - charges)
    );
    assert_ne!(five.days[0].day.charges, zero.days[0].day.charges);
    assert_eq!(zero.days[0].day.charges, days[0].charges);
}

#[test]
fn every_kept_day_and_trade_satisfies_the_decomposition_identity() {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(date!(2026 - 10 - 29), &day, Some(5), None, None)];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    for settings in [
        Settings::default(),
        percent(5_000_000),
        Settings {
            slippage_scope: SlippageScope::EntryOnly,
            ..percent(5_000_000)
        },
    ] {
        let view = adjust(&stored, &settings, &run(true));
        for kept in view.days.iter().filter(|view| view.kept) {
            let day = &kept.day;
            let reference = day.gross_pnl.unwrap() + day.spread_slippage.unwrap();
            let pct = kept.pct_slippage.unwrap_or(0);
            let net = reference - day.spread_slippage.unwrap() - pct - day.charges.unwrap();
            assert_eq!(day.net_pnl, Some(net), "{settings:?}");
        }
        for trade in &view.trades {
            let t = &trade.trade;
            let reference = i128::from(t.gross_pnl.unwrap() + t.spread_slippage.unwrap()) * NANO;
            let net = reference
                - i128::from(t.spread_slippage.unwrap()) * NANO
                - trade.pct_slippage.unwrap_or(0)
                - t.charges.unwrap();
            assert_eq!(t.net_pnl, Some(net), "{settings:?}");
        }
    }
    let entries = adjust(
        &stored,
        &Settings {
            slippage_scope: SlippageScope::EntryOnly,
            ..percent(5_000_000)
        },
        &run(true),
    );
    assert_eq!(
        entries.trades[0].pct_slippage,
        Some((10_140 - 10_085) * 65 * NANO)
    );
}

#[test]
fn a_day_a_filter_removes_is_flat_and_counted_and_a_gap_leaves_the_series() {
    let first = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let second = numbered(date!(2026 - 10 - 30), SECOND_0 + DAY, 9_010, 3, 2);
    let days = [
        daily(date!(2026 - 10 - 29), &first, Some(5), Some(1_500), None),
        daily(date!(2026 - 10 - 30), &second, Some(4), Some(1_600), None),
        gap(date!(2026 - 10 - 31)),
    ];
    let fills: Vec<_> = first.fills.iter().chain(&second.fills).cloned().collect();
    let trades: Vec<_> = first.trades.iter().chain(&second.trades).cloned().collect();
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &[],
    };
    let dte = Settings {
        dte: Some(vec![4]),
        ..Settings::default()
    };
    let view = adjust(&stored, &dte, &run(true));
    assert_eq!(view.days[0].day.status, DayStatus::Filtered);
    assert_eq!(view.days[0].removed_by.as_deref(), Some("dte"));
    assert_eq!(view.days[0].day.net_pnl, Some(0));
    assert!(!view.days[0].kept && view.days[1].kept && !view.days[2].kept);
    assert_eq!(view.trades.len(), 1);
    assert_eq!(view.trades[0].trade.entry_date, date!(2026 - 10 - 30));
    assert_eq!(view.metrics.days_total.value, Some(Value::Whole(2)));
    assert_eq!(view.metrics.days_traded.value, Some(Value::Whole(1)));
    assert_eq!(
        view.metrics.net_pnl.value.unwrap(),
        Value::Whole(view.days[1].day.net_pnl.unwrap())
    );
    assert_eq!(
        view.record.removed_days,
        BTreeMap::from([("dte".to_string(), 1)])
    );
    assert_eq!((view.record.kept_days, view.record.gap_days), (1, 1));
    assert_eq!(view.record.sessions_per_year, Some(365.25));
    let at_value = Settings {
        vix: Some(VixFilter {
            op: VixOp::Above,
            value_x100: 1_500,
            at: VixAt::DayOpen,
            origin: None,
        }),
        ..Settings::default()
    };
    let view = adjust(&stored, &at_value, &run(true));
    assert_eq!(view.days[0].removed_by.as_deref(), Some("vix"));
    assert!(view.days[1].kept);
}

#[test]
fn a_run_with_no_brokerage_plan_says_excl_brokerage() {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(date!(2026 - 10 - 29), &day, Some(5), None, None)];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    let without = adjust(&stored, &Settings::default(), &run(false));
    assert!(
        without
            .metrics
            .labels
            .iter()
            .any(|label| label == EXCLUDING_BROKERAGE)
    );
    assert_eq!(
        without.trades[0]
            .trade
            .charges
            .map(|c| c < day.trades[0].charges.unwrap()),
        Some(true)
    );
    let with = adjust(&stored, &Settings::default(), &run(true));
    assert!(
        !with
            .metrics
            .labels
            .iter()
            .any(|label| label == EXCLUDING_BROKERAGE)
    );
    assert_eq!(with.trades[0].pct_slippage, None);
    assert_eq!(with.days[0].pct_slippage, None);
}

#[test]
fn the_base_view_is_the_strategy_s_own_filters_and_percentage() {
    let document = edited(|_| {}).document.unwrap();
    let base = base_settings(&document);
    assert_eq!(base.slippage_pct_ppb, Some(5_000_000));
    assert_eq!(base.slippage_scope, SlippageScope::EveryFill);
    assert_eq!(base.dte, Some(vec![0, 1, 2, 3, 4, 5, 6]));
    assert_eq!(
        (base.vix, base.weekdays, base.excluded_dates, base.regimes),
        (None, None, None, None)
    );
}

#[test]
fn an_unknown_settlement_without_an_exit_fill_keeps_the_day_s_charges_unknown() {
    use crate::sim::book::Sim;
    use crate::sim::order::Context;
    use crate::sim::support::{Script, ce, order};
    let date = date!(2026 - 11 - 03);
    let mut quotes = Script::default();
    quotes.quote(ce(), SECOND_0, 10_000, 10_000, 10_000);
    quotes.quote(ce(), SECOND_0 + 1, 10_000, 10_000, 10_000);
    let mut sim = Sim::new(
        Context {
            date,
            close_second: SECOND_0 + 1_000,
            exchange: Exchange::Nse,
            tables: tables(false),
            model: crate::sim::fill::Model::NEXT_TOUCH,
        },
        "NIFTY",
        1,
        1,
    );
    quotes.at_now(SECOND_0);
    sim.decide(
        &quotes,
        SECOND_0,
        order(ce(), 0, Side::Buy, crate::results::fills::FillReason::Entry),
    )
    .unwrap();
    quotes.at_now(SECOND_0 + 1);
    sim.fill_pending(&quotes, SECOND_0 + 1);
    let day = sim.close_day();
    let days = [daily(date, &day, Some(0), None, None)];
    assert_eq!(day.trades[0].exit_fill_id, None);
    assert_eq!(days[0].charges, None);
    let view = adjust(
        &Stored {
            fills: &day.fills,
            trades: &day.trades,
            days: &days,
            path: &[],
        },
        &percent(50_000_000),
        &run(false),
    );
    assert_eq!(view.days[0].day.charges, None);
    assert_eq!(view.days[0].day.net_pnl, None);
    assert_eq!(view.trades[0].trade.charges, None);
}

#[test]
fn a_view_recomputes_the_wide_metrics_from_what_it_keeps() {
    let (one, two) = (date!(2026 - 10 - 29), date!(2026 - 10 - 30));
    let first = simulated(one, SECOND_0, 12_710);
    let second = numbered(two, SECOND_0 + DAY, 12_710, 10, 10);
    let days = [
        daily(one, &first, Some(5), Some(1_500), Some(1_525)),
        daily(two, &second, Some(4), Some(1_500), Some(1_525)),
    ];
    let fills: Vec<Fill> = first.fills.iter().chain(&second.fills).cloned().collect();
    let trades: Vec<Trade> = first.trades.iter().chain(&second.trades).cloned().collect();
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &[],
    };
    let whole = adjust(&stored, &Settings::default(), &run(true));
    let kept = Settings {
        excluded_dates: Some(vec![two]),
        ..Settings::default()
    };
    let view = adjust(&stored, &kept, &run(true));
    let lots_opened = |day: &crate::sim::day::Day| -> u64 {
        let opening = day.fills.iter().filter(|fill| fill.opens);
        opening.map(|fill| fill.lots as u64).sum()
    };
    assert_eq!(
        whole.metrics.net_pnl_per_lot.n,
        lots_opened(&first) + lots_opened(&second)
    );
    assert_eq!(view.metrics.net_pnl_per_lot.n, lots_opened(&first));
    assert_eq!(view.metrics.cost_per_trade.n, first.trades.len() as u64);
    assert_eq!(view.metrics.avg_day.n, 2);
    assert_ne!(whole.metrics.avg_day.value, view.metrics.avg_day.value);
    assert_eq!(whole.metrics.intraday_max_drawdown.value, None);
    assert!(view.metrics.sharpe.value.is_some());
    assert!(
        view.metrics
            .labels
            .iter()
            .any(|label| label == "Sharpe of P&L")
    );
    let components = view.metrics.charges_by_component.value.expect("components");
    let summed: i64 = components.values().map(|total| total.expect("known")).sum();
    let charges = view.metrics.charges.value.expect("charges");
    let Value::Whole(charges) = charges else {
        panic!("charges are whole paise");
    };
    assert!(
        (charges..charges + 9).contains(&summed),
        "{summed} against {charges}"
    );
}

#[test]
fn the_rates_given_to_a_view_reach_its_sharpe() {
    let day = simulated(date!(2026 - 10 - 29), SECOND_0, 12_710);
    let days = [daily(
        date!(2026 - 10 - 29),
        &day,
        Some(5),
        Some(1_500),
        Some(1_525),
    )];
    let stored = Stored {
        fills: &day.fills,
        trades: &day.trades,
        days: &days,
        path: &[],
    };
    let mut rated = run(true);
    rated.risk_free_rates = vec![RateUsed {
        id: 1,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 50_000_000,
    }];
    let view = adjust(&stored, &Settings::default(), &rated);
    assert!(
        !view
            .metrics
            .labels
            .iter()
            .any(|label| label == "Sharpe of P&L")
    );
    assert_eq!(view.record.risk_free_rates.len(), 1);
}
