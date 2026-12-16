use super::*;
use crate::metrics::slippage_split::{Parts, fill_parts};
use crate::sim::book::Sim;
use crate::sim::day::Day;
use crate::sim::fill::Model;
use crate::sim::support::{OPEN, Script, ce, context, order};

const EXIT: u64 = OPEN + 10;

type Worked = (i64, i64, i64, i64);

const WORKED: [(u64, [Worked; 2]); 3] = [
    (0, [(9_990, 650, 650, 0), (8_030, 1_950, 1_950, 0)]),
    (
        1,
        [(9_970, 1_950, 650, 1_300), (8_060, 3_900, 1_950, 1_950)],
    ),
    (2, [(10_005, -325, 650, -975), (8_000, 0, 1_950, -1_950)]),
];

fn quoted() -> Script {
    let mut script = Script::default();
    for (second, ltp, bid, ask) in [
        (OPEN, 10_000, 9_990, 10_010),
        (OPEN + 1, 9_985, 9_970, 10_000),
        (OPEN + 2, 10_020, 10_005, 10_035),
        (EXIT, 8_000, 7_980, 8_030),
        (EXIT + 1, 8_050, 8_040, 8_060),
        (EXIT + 2, 7_990, 7_970, 8_000),
    ] {
        script.quote(ce(), second, ltp, bid, ask);
    }
    script
}

fn traded_at(delay_seconds: u64) -> Day {
    let script = quoted();
    let mut context = context();
    context.model = Model::Touch { delay_seconds };
    let mut sim = Sim::new(context, "NIFTY", 1, 1);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    for now in OPEN + 1..=EXIT + 3 {
        script.at_now(now);
        sim.fill_pending(&script, now);
        if now == EXIT {
            sim.exit(&script, EXIT, 0, FillReason::TimeExit).unwrap();
        }
    }
    sim.close_day()
}

fn analysed_at(delay_seconds: u64) -> (Day, SlippageAnalysis) {
    let day = traded_at(delay_seconds);
    let trades: Vec<ViewTrade> = day
        .trades
        .iter()
        .map(|trade| ViewTrade {
            trade: trade.clone(),
            pct_slippage: None,
        })
        .collect();
    let kept = BTreeSet::from([day.fills[0].date]);
    let analysis = slippage_analysis(&SlippageInput {
        kind: crate::exchange::UnderlyingKind::Index,
        fills: &day.fills,
        trades: &trades,
        kept: &kept,
        percentage: None,
        floors: &crate::results::floors::SaleFloors::default(),
        events: &[],
    });
    (day, analysis)
}

fn paise(metric: &Metric) -> Option<i64> {
    whole(metric).0
}

#[test]
fn each_fill_is_its_spread_plus_its_delay_worked_out_by_hand_at_delays_0_1_and_2() {
    for (delay, worked) in WORKED {
        let day = traded_at(delay);
        assert_eq!(day.fills.len(), 2, "delay {delay}");
        for (fill, (price, total, spread, moved)) in day.fills.iter().zip(worked) {
            let parts = fill_parts(fill);
            assert_eq!(
                (
                    fill.fill_price,
                    fill.spread_slippage,
                    parts.spread,
                    parts.delay
                ),
                (price, Some(total), Some(spread), Some(moved)),
                "delay {delay}, fill {}",
                fill.fill_id
            );
            assert_eq!(spread + moved, total, "delay {delay}");
        }
    }
}

#[test]
fn at_a_delay_of_0_every_fill_pays_its_spread_and_no_delay() {
    let day = traded_at(0);
    for fill in &day.fills {
        assert_eq!(fill.ts, fill.decision_ts, "fill {}", fill.fill_id);
        assert_eq!(fill_parts(fill).delay, Some(0), "fill {}", fill.fill_id);
        assert!(fill_parts(fill).spread.unwrap() > 0);
    }
}

#[test]
fn the_analysis_shows_total_spread_and_delay_side_by_side_at_each_delay() {
    let expected = [
        (0, (2_600, 2_600, 0), (650, 650, 0), (1_950, 1_950, 0)),
        (
            1,
            (5_850, 2_600, 3_250),
            (1_950, 650, 1_300),
            (3_900, 1_950, 1_950),
        ),
        (
            2,
            (-325, 2_600, -2_925),
            (-325, 650, -975),
            (0, 1_950, -1_950),
        ),
    ];
    for (delay, total, entries, exits) in expected {
        let (_, analysis) = analysed_at(delay);
        let split = &analysis.split;
        let side = |measured: &Metric, parts: &Parts| {
            (
                paise(measured).unwrap(),
                paise(&parts.spread).unwrap(),
                paise(&parts.delay).unwrap(),
            )
        };
        assert_eq!(side(&analysis.total, &split.total), total, "delay {delay}");
        assert_eq!(side(&analysis.entries, &split.entries), entries);
        assert_eq!(side(&analysis.exits, &split.exits), exits);
        assert_eq!(
            (
                split.total.spread.n,
                split.total.delay.n,
                split.entries.delay.n
            ),
            (2, 2, 1)
        );
        let trade = (total.0 as f64, total.1 as f64, total.2 as f64);
        let per_trade = (
            real(&analysis.per_trade).0,
            real(&split.per_trade.spread).0,
            real(&split.per_trade.delay).0,
        );
        assert_eq!(per_trade, trade, "delay {delay}");
        let per_fill = (real(&split.per_fill.spread), real(&split.per_fill.delay));
        assert_eq!(
            per_fill,
            ((total.1 as f64 / 2.0, 2), (total.2 as f64 / 2.0, 2)),
            "delay {delay}"
        );
        assert!(analysis.labels.iter().all(|label| !label.contains("touch")));
    }
}

#[test]
fn by_leg_by_hour_and_the_worst_fills_carry_both_parts_at_each_delay() {
    for (delay, [entry, exit]) in WORKED {
        let (_, analysis) = analysed_at(delay);
        let legs: Vec<_> = analysis
            .by_leg
            .iter()
            .map(|row| {
                let figures = &row.figures;
                (
                    row.side,
                    figures.slippage_paise,
                    figures.spread_paise,
                    figures.delay_paise,
                )
            })
            .collect();
        let row = |side, (_, total, spread, moved): Worked| {
            (side, Some(total), Some(spread), Some(moved))
        };
        assert_eq!(
            legs,
            [row("buy", exit), row("sell", entry)],
            "delay {delay}"
        );
        let hours: Vec<_> = analysis
            .by_hour
            .iter()
            .map(|row| (row.hour, row.figures.spread_paise, row.figures.delay_paise))
            .collect();
        assert_eq!(
            hours,
            [(9, Some(entry.2 + exit.2), Some(entry.3 + exit.3))],
            "delay {delay}"
        );
        let worst: Vec<_> = analysis
            .worst
            .iter()
            .map(|row| {
                (
                    row.fill_id,
                    row.decision_touch_paise,
                    row.slippage_paise,
                    row.spread_paise,
                    row.delay_paise,
                )
            })
            .collect();
        assert_eq!(
            worst,
            [
                (2, Some(8_030), exit.1, Some(exit.2), Some(exit.3)),
                (1, Some(9_990), entry.1, Some(entry.2), Some(entry.3)),
            ],
            "delay {delay}"
        );
    }
}
