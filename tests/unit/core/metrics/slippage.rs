use super::*;
use crate::adjust::slippage::Percentage;
use crate::metrics::value::{Unit, Value};
use crate::results::fills::{DecisionPrices, Fill, FillReason, Side};
use crate::results::settings::SlippageScope;
use crate::results::support::{fill, trade};
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const KEPT: Date = date!(2026 - 10 - 29);
const REMOVED: Date = date!(2026 - 10 - 30);
const AT_0920: i64 = 1_793_245_801_000;
const AT_1005: i64 = 1_793_248_501_000;
const AT_1400: i64 = 1_793_262_601_000;
const AT_1515: i64 = 1_793_267_101_000;
const AT_1530: i64 = 1_793_268_000_000;
const NEXT_0920: i64 = 1_793_332_201_000;
const NEXT_1020: i64 = 1_793_335_801_000;
const HALF_PERCENT: i64 = 5_000_000;

fn settled(id: u32) -> Fill {
    Fill {
        ts: AT_1530,
        leg: 2,
        side: Side::Buy,
        opens: false,
        fill_price: 0,
        spread_slippage: Some(0),
        reason: FillReason::Expiry,
        ..fill(id)
    }
}

type Leg = (u16, Side, bool, i64);

fn p(id: u32, (leg, side, opens, quantity): Leg, ts: i64, prices: [i64; 5]) -> Fill {
    let [price, ltp, bid, ask, slippage] = prices;
    Fill {
        ts,
        date: if ts >= NEXT_0920 { REMOVED } else { KEPT },
        decision_ts: ts - 1_000,
        leg,
        side,
        opens,
        quantity,
        fill_price: price,
        decision: DecisionPrices {
            ltp: Some(ltp),
            bid: Some(bid),
            ask: Some(ask),
        },
        spread_slippage: Some(slippage),
        fill_delay_seconds: 1,
        reason: if opens {
            FillReason::Entry
        } else {
            FillReason::StopLoss
        },
        ..fill(id)
    }
}

fn fills() -> Vec<Fill> {
    let short = |opens| (0, if opens { Side::Sell } else { Side::Buy }, opens, 65);
    let long = |opens| (1, if opens { Side::Buy } else { Side::Sell }, opens, 130);
    vec![
        p(
            1,
            short(true),
            AT_0920,
            [9_980, 10_000, 9_990, 10_010, 1_300],
        ),
        p(
            2,
            short(false),
            AT_1515,
            [8_030, 8_000, 7_990, 8_020, 1_950],
        ),
        p(3, long(true), AT_0920, [5_010, 5_000, 4_995, 5_005, 1_300]),
        p(
            4,
            long(false),
            AT_1005,
            [6_010, 6_000, 6_010, 6_030, -1_300],
        ),
        p(
            5,
            short(true),
            NEXT_0920,
            [9_000, 9_200, 9_190, 9_210, 13_000],
        ),
        p(
            6,
            short(false),
            NEXT_1020,
            [9_400, 9_200, 9_190, 9_210, 13_000],
        ),
        p(
            7,
            (2, Side::Sell, true, 65),
            AT_1400,
            [1_990, 2_000, 1_990, 2_010, 650],
        ),
        settled(8),
    ]
}

fn viewed(trade_id: u32, leg: u16, side: Side, ends: (u32, u32), slippage: i64) -> ViewTrade {
    ViewTrade {
        trade: Trade {
            leg,
            side,
            entry_date: KEPT,
            entry_fill_id: ends.0,
            exit_fill_id: Some(ends.1),
            spread_slippage: Some(slippage),
            ..trade(trade_id)
        },
        pct_slippage: None,
    }
}

fn trades() -> Vec<ViewTrade> {
    vec![
        viewed(1, 0, Side::Sell, (1, 2), 3_250),
        viewed(2, 1, Side::Buy, (3, 4), 0),
        viewed(4, 2, Side::Sell, (7, 8), 650),
    ]
}

fn analysed(fills: &[Fill], percentage: Option<Percentage>) -> SlippageAnalysis {
    let kept = BTreeSet::from([KEPT]);
    slippage_analysis(&SlippageInput {
        kind: crate::exchange::UnderlyingKind::Index,
        fills,
        trades: &trades(),
        kept: &kept,
        percentage,
        floors: &crate::results::floors::SaleFloors::default(),
        events: &[],
    })
}

fn every_fill() -> Option<Percentage> {
    Some(Percentage {
        ppb: HALF_PERCENT,
        scope: SlippageScope::EveryFill,
    })
}

fn whole(metric: &Metric) -> (Option<i64>, u64) {
    let value = match metric.value {
        Some(Value::Whole(value)) => Some(value),
        None => None,
        Some(Value::Real(real)) => panic!("{real} is not whole"),
    };
    (value, metric.n)
}

fn real(metric: &Metric) -> (f64, u64) {
    match metric.value {
        Some(Value::Real(value)) => (value, metric.n),
        other => panic!("{other:?} is not real"),
    }
}

#[test]
fn the_measured_slippage_of_the_kept_fills_is_worked_out_by_hand() {
    let analysis = analysed(&fills(), every_fill());
    assert_eq!(whole(&analysis.total), (Some(3_900), 5));
    assert_eq!(analysis.total.unit, Unit::Paise);
    assert_eq!(whole(&analysis.entries), (Some(3_250), 3));
    assert_eq!(whole(&analysis.exits), (Some(650), 2));
    assert_eq!(real(&analysis.per_trade), (1_300.0, 3));
    assert_eq!(real(&analysis.per_fill), (780.0, 5));
    let (share, n) = real(&analysis.share_of_premium);
    assert!((share - 3_900.0 / 2_732_600.0).abs() < 1e-15, "{share}");
    assert_eq!((n, analysis.share_of_premium.unit), (5, Unit::Ratio));
    assert_eq!(analysis.unknown_fills, 0);
    assert!(analysis.labels.is_empty(), "{:?}", analysis.labels);
}

#[test]
fn the_measured_slippage_is_its_spread_plus_its_delay_worked_out_by_hand() {
    let split = analysed(&fills(), every_fill()).split;
    let parts =
        |parts: &crate::metrics::slippage_split::Parts| (whole(&parts.spread), whole(&parts.delay));
    assert_eq!(parts(&split.total), ((Some(1_950), 5), (Some(1_950), 5)));
    assert_eq!(parts(&split.entries), ((Some(1_950), 3), (Some(1_300), 3)));
    assert_eq!(parts(&split.exits), ((Some(0), 2), (Some(650), 2)));
    assert_eq!(real(&split.per_trade.spread), (650.0, 3));
    assert_eq!(real(&split.per_trade.delay), (650.0, 3));
    assert_eq!(real(&split.per_fill.spread), (390.0, 5));
    assert_eq!(real(&split.per_fill.delay), (390.0, 5));
}

#[test]
fn what_the_percentage_takes_is_beside_it_under_the_same_view() {
    let analysis = analysed(&fills(), every_fill());
    assert_eq!(whole(&analysis.percentage), (Some(13_663), 5));
    assert_eq!(whole(&analysis.percentage_entries), (Some(7_147), 3));
    assert_eq!(whole(&analysis.percentage_exits), (Some(6_517), 2));
    let entries_only = analysed(
        &fills(),
        Some(Percentage {
            ppb: HALF_PERCENT,
            scope: SlippageScope::EntryOnly,
        }),
    );
    assert_eq!(whole(&entries_only.percentage), (Some(7_147), 3));
    assert_eq!(whole(&entries_only.percentage_exits), (Some(0), 0));
}

#[test]
fn an_unset_percentage_is_unset_never_a_zero() {
    let analysis = analysed(&fills(), None);
    assert_eq!(whole(&analysis.percentage), (None, 0));
    assert_eq!(whole(&analysis.percentage_entries), (None, 0));
    assert_eq!(analysis.labels, ["slippage % not set"]);
    assert!(
        analysis
            .by_leg
            .iter()
            .all(|row| row.figures.percentage_paise.is_none())
    );
}

#[test]
fn by_leg_and_side_each_fill_counts_under_the_side_its_order_traded() {
    let analysis = analysed(&fills(), every_fill());
    let rows: Vec<_> = analysis
        .by_leg
        .iter()
        .map(|row| {
            (
                row.leg,
                row.side,
                row.figures.fills,
                row.figures.slippage_paise,
                row.figures.premium_paise,
                row.figures.percentage_paise,
                (row.figures.spread_paise, row.figures.delay_paise),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                0,
                "buy",
                1,
                Some(1_950),
                521_950,
                Some(2_610),
                (Some(1_300), Some(650))
            ),
            (
                0,
                "sell",
                1,
                Some(1_300),
                648_700,
                Some(3_244),
                (Some(650), Some(650))
            ),
            (
                1,
                "buy",
                1,
                Some(1_300),
                651_300,
                Some(3_257),
                (Some(650), Some(650))
            ),
            (
                1,
                "sell",
                1,
                Some(-1_300),
                781_300,
                Some(3_907),
                (Some(-1_300), Some(0))
            ),
            (
                2,
                "sell",
                1,
                Some(650),
                129_350,
                Some(647),
                (Some(650), Some(0))
            ),
        ]
    );
    let share = analysis.by_leg[0].figures.share_of_premium.unwrap();
    assert!((share - 1_950.0 / 521_950.0).abs() < 1e-15);
}

#[test]
fn by_time_of_day_each_fill_falls_in_its_ist_hour() {
    let analysis = analysed(&fills(), every_fill());
    let rows: Vec<_> = analysis
        .by_hour
        .iter()
        .map(|row| {
            let figures = &row.figures;
            let parts = (figures.spread_paise, figures.delay_paise);
            (row.hour, figures.fills, figures.slippage_paise, parts)
        })
        .collect();
    assert_eq!(
        rows,
        [
            (9, 2, Some(2_600), (Some(1_300), Some(1_300))),
            (10, 1, Some(-1_300), (Some(-1_300), Some(0))),
            (14, 1, Some(650), (Some(650), Some(0))),
            (15, 1, Some(1_950), (Some(1_300), Some(650))),
        ]
    );
}

#[test]
fn the_distribution_of_each_fills_slippage_has_its_quantiles_and_ten_bins() {
    let spread = analysed(&fills(), every_fill()).distribution;
    assert_eq!(spread.n, 5);
    assert_eq!(
        (spread.min_paise, spread.max_paise),
        (Some(-1_300), Some(1_950))
    );
    assert_eq!(spread.p25_paise, Some(650.0));
    assert_eq!(spread.median_paise, Some(1_300.0));
    assert_eq!(spread.p75_paise, Some(1_300.0));
    let p95 = spread.p95_paise.unwrap();
    assert!((p95 - 1_820.0).abs() < 1e-9, "{p95}");
    let bins: Vec<_> = spread
        .bins
        .iter()
        .map(|bin| (bin.from_paise, bin.to_paise, bin.fills))
        .collect();
    assert_eq!(bins.len(), 10);
    assert_eq!(bins[0], (-1_300, -974, 1));
    assert_eq!(bins[5], (330, 656, 1));
    assert_eq!(bins[7], (982, 1_308, 2));
    assert_eq!(bins[9], (1_634, 1_960, 1));
    assert_eq!(bins.iter().map(|bin| bin.2).sum::<u64>(), 5);
}

#[test]
fn each_fill_is_counted_by_the_seconds_from_its_decision_to_its_fill() {
    let mut moved = fills();
    moved[0].decision_ts = moved[0].ts - 3_000;
    moved[1].fill_delay_seconds = 5;
    let analysis = analysed(&moved, None);
    let delays: Vec<_> = analysis
        .fill_delays
        .iter()
        .map(|delay| (delay.seconds, delay.fills))
        .collect();
    assert_eq!(delays, [(1, 4), (3, 1)]);
}

#[test]
fn a_view_with_no_fills_has_nothing_to_measure() {
    let analysis = analysed(&[], None);
    assert_eq!(whole(&analysis.total), (Some(0), 0));
    assert_eq!(analysis.per_fill.value, None);
    assert_eq!(analysis.share_of_premium.value, None);
    assert_eq!(analysis.distribution.n, 0);
    assert!(analysis.distribution.bins.is_empty());
    assert!(analysis.worst.is_empty() && analysis.by_hour.is_empty());
}

#[path = "slippage_floor.rs"]
mod floor;

#[path = "slippage_unknown.rs"]
mod unknown;

#[path = "slippage_worst.rs"]
mod worst;

#[path = "slippage_delays.rs"]
mod delays;
