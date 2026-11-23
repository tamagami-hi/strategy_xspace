use super::*;
use crate::costs::units::NANO;
use crate::metrics::support::{net_day, traded};
use time::Date;
use time::macros::date;

const MON: Date = date!(2026 - 08 - 03);
const TUE: Date = date!(2026 - 08 - 04);
const WED: Date = date!(2026 - 08 - 05);

fn point(date: Date, ts: i64, equity: i64) -> EquityPoint {
    EquityPoint {
        ts,
        date,
        realised: equity,
        unrealised: 0,
        equity,
        open_positions: 1,
    }
}

fn run() -> Vec<EquityPoint> {
    vec![
        point(MON, 10, 0),
        point(MON, 11, 500),
        point(TUE, 20, 500),
        point(TUE, 21, 9_500),
        point(WED, 30, 9_500),
        point(WED, 31, 9_900),
        point(WED, 32, 9_800),
    ]
}

fn cost(date: Date, ts: i64, paise: i64) -> FillCost {
    FillCost {
        date,
        ts,
        nano: i128::from(paise) * NANO,
    }
}

fn values(curve: &[ViewPoint]) -> Vec<(i64, Option<i64>)> {
    curve
        .iter()
        .map(|point| (point.point.ts, point.equity))
        .collect()
}

#[test]
fn a_removed_day_contributes_nothing_and_its_points_are_left_out() {
    let mut days = vec![net_day(MON, 500), net_day(TUE, 9_000), net_day(WED, 300)];
    days[1].kept = false;
    let curve = view_curve(&run(), &days, &[]);
    assert_eq!(
        values(&curve),
        [
            (10, Some(0)),
            (11, Some(500)),
            (30, Some(500)),
            (31, Some(900)),
            (32, Some(800)),
        ]
    );
}

#[test]
fn each_fills_charges_come_off_from_its_own_second_on() {
    let days = vec![traded(MON, 500, 0, 0, 30)];
    let costs = [cost(MON, 10, 10), cost(MON, 11, 20)];
    let curve = view_curve(&run()[..2], &days, &costs);
    assert_eq!(values(&curve), [(10, Some(-10)), (11, Some(470))]);
}

#[test]
fn a_days_last_point_is_its_net_exactly() {
    let days = vec![traded(MON, 500, 0, 0, 31)];
    let costs = [FillCost {
        date: MON,
        ts: 10,
        nano: 30 * NANO + 1,
    }];
    let curve = view_curve(&run()[..2], &days, &costs);
    assert_eq!(values(&curve), [(10, Some(-31)), (11, Some(469))]);
}

#[test]
fn from_the_first_kept_day_of_unknown_net_on_every_value_is_unknown() {
    let mut days = vec![net_day(MON, 500), net_day(TUE, 9_000), net_day(WED, 300)];
    days[1].day.net_pnl = None;
    let curve = view_curve(&run(), &days, &[]);
    assert_eq!(values(&curve)[..2], [(10, Some(0)), (11, Some(500))]);
    assert!(curve[2..].iter().all(|point| point.equity.is_none()));
    assert_eq!(curve.len(), 7);
}

#[test]
fn a_removed_day_of_unknown_net_leaves_the_later_days_known() {
    let mut days = vec![net_day(MON, 500), net_day(TUE, 9_000), net_day(WED, 300)];
    days[1].day.net_pnl = None;
    days[1].kept = false;
    let curve = view_curve(&run(), &days, &[]);
    assert_eq!(curve.last().unwrap().equity, Some(800));
}

#[test]
fn a_view_that_moves_no_price_is_drawn_by_the_second() {
    let mut days = vec![net_day(MON, 500), net_day(TUE, 9_000)];
    assert!(!moves_prices(&days));
    days[0].pct_slippage = Some(0);
    assert!(!moves_prices(&days));
    days[1].pct_slippage = Some(40);
    assert!(moves_prices(&days));
    days[1].kept = false;
    assert!(!moves_prices(&days));
}
