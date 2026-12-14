use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named};
use crate::backtest::support::sessions;
use crate::clock::unix_second;
use crate::registry::log::{LOG_FILE, read_log};
use crate::registry::support::registered;
use crate::registry::table::Registry;
use crate::spec::document::{ChainPick, Direction};
use crate::spec::values::{ParamOr, Ratio};
use crate::tables::RiskFreeRateRow;
use crate::view::View;
use std::sync::Arc;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const FIVE_AND_A_QUARTER: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 52_500_000,
};

fn registry() -> Registry {
    let (folder, _) = registered(&fixtures().join("examples"));
    read_log(&std::fs::read(folder.path().join(LOG_FILE)).unwrap()).registry
}

fn view<'r>(ids: &'r Registry, date: Date, at: Time) -> View<'r> {
    let day = DayColumns::open(
        &fixtures().join("examples"),
        named("NIFTY"),
        date,
        &WIRE_ORDER,
    )
    .unwrap();
    let mut view = View::new(Arc::new(day), ids);
    view.advance(unix_second(date, at));
    view
}

fn on_ltp<'a>() -> Selecting<'a> {
    Selecting {
        price: SelectionPrice::Ltp,
        rates: &[],
        sessions: &[],
        wing: false,
    }
}

fn paise(value: i64) -> ParamOr<i64> {
    ParamOr::Literal(value)
}

fn ratio(ppb: i64) -> ParamOr<Ratio> {
    ParamOr::Literal(Ratio(ppb))
}

fn range(lower: i64, upper: i64) -> StrikeRule {
    StrikeRule::PremiumRange {
        lower_paise: paise(lower),
        upper_paise: paise(upper),
    }
}

fn closest(target: i64) -> StrikeRule {
    StrikeRule::ClosestPremium {
        target_paise: paise(target),
        max_deviation_paise: None,
    }
}

fn gte(threshold: i64) -> StrikeRule {
    StrikeRule::PremiumGte {
        threshold_paise: paise(threshold),
    }
}

fn lte(threshold: i64) -> StrikeRule {
    StrikeRule::PremiumLte {
        threshold_paise: paise(threshold),
    }
}

fn width(ppb: i64, direction: Direction) -> StrikeRule {
    StrikeRule::StraddleWidth {
        multiplier: ratio(ppb),
        direction,
    }
}

fn picked(pick: ChainPick) -> StrikeRule {
    StrikeRule::ChainPick {
        pick,
        picked_on: "2026-10-26T09:20:15".to_string(),
    }
}

#[test]
fn a_premium_range_takes_the_strike_nearest_atm_with_its_price_in_the_range_ends_included() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let at = |rule, side| strike_position(&snapshot, &rule, side, &on_ltp());
    assert_eq!(snapshot.atm(), Some(5));
    assert_eq!(at(range(6_000, 9_000), OptionSide::Ce), Ok(6));
    assert_eq!(at(range(6_000, 9_000), OptionSide::Pe), Ok(4));
    assert_eq!(at(range(8_670, 8_670), OptionSide::Ce), Ok(6));
    assert_eq!(at(range(7_170, 7_170), OptionSide::Ce), Ok(7));
    assert_eq!(at(range(1, 2), OptionSide::Ce), Err(Unresolved::NoStrike));
}

#[test]
fn a_closest_premium_takes_the_nearest_price_and_a_tie_the_strike_nearer_atm() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let at = |rule, side| strike_position(&snapshot, &rule, side, &on_ltp());
    assert_eq!(at(closest(9_000), OptionSide::Ce), Ok(6));
    assert_eq!(at(closest(9_420), OptionSide::Ce), Ok(5));
    assert_eq!(at(closest(7_920), OptionSide::Ce), Ok(6));
    assert_eq!(at(closest(7_460), OptionSide::Pe), Ok(4));
}

#[test]
fn premium_gte_is_the_farthest_otm_at_or_above_and_premium_lte_the_nearest_atm_at_or_below() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let at = |rule, side| strike_position(&snapshot, &rule, side, &on_ltp());
    assert_eq!(at(gte(5_000), OptionSide::Ce), Ok(8));
    assert_eq!(at(gte(5_000), OptionSide::Pe), Ok(2));
    assert_eq!(at(gte(5_670), OptionSide::Ce), Ok(8));
    assert_eq!(at(gte(99_999), OptionSide::Ce), Err(Unresolved::NoStrike));
    assert_eq!(at(lte(9_000), OptionSide::Ce), Ok(6));
    assert_eq!(at(lte(9_000), OptionSide::Pe), Ok(4));
    assert_eq!(at(lte(8_670), OptionSide::Ce), Ok(6));
    assert_eq!(at(lte(1), OptionSide::Pe), Err(Unresolved::NoStrike));
}

#[test]
fn a_premium_rule_reads_the_selection_price_never_only_the_ltp() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:24:12));
    let snapshot = frame.latest().unwrap();
    let mid = Selecting {
        price: SelectionPrice::Mid,
        ..on_ltp()
    };
    assert_eq!(snapshot.atm(), Some(4));
    assert_eq!(
        strike_position(&snapshot, &gte(9_155), OptionSide::Ce, &on_ltp()),
        Ok(4)
    );
    assert_eq!(
        strike_position(&snapshot, &gte(9_155), OptionSide::Ce, &mid),
        Ok(5)
    );
}

#[test]
fn a_strike_with_no_known_price_is_left_out_of_a_premium_rule() {
    let ids = registry();
    let zeroed = view(&ids, date!(2026 - 10 - 20), time!(09:20:00));
    let snapshot = zeroed.latest().unwrap();
    assert_eq!(
        snapshot.price(chain_side(OptionSide::Ce), PriceField::Ltp, 5),
        None
    );
    assert_eq!(
        strike_position(&snapshot, &closest(10_200), OptionSide::Ce, &on_ltp()),
        Ok(6)
    );
}

#[test]
fn a_rule_that_needs_atm_on_a_frame_with_no_spot_is_unresolved_but_premium_gte_needs_none() {
    let golden = fixtures().join("registry").join("registry.v1.sensex.log");
    let ids = read_log(&std::fs::read(golden).unwrap()).registry;
    let day = DayColumns::open(
        &fixtures().join("archive"),
        named("NIFTY"),
        date!(2026 - 09 - 01),
        &WIRE_ORDER,
    )
    .unwrap();
    let mut frame = View::new(Arc::new(day), &ids);
    frame.advance(unix_second(date!(2026 - 09 - 01), time!(09:15:03)));
    let snapshot = frame.latest().unwrap();
    assert_eq!(snapshot.spot(), None);
    let at = |rule, side| strike_position(&snapshot, &rule, side, &on_ltp());
    assert_eq!(
        at(range(1, i64::MAX), OptionSide::Ce),
        Err(Unresolved::NoSpot)
    );
    assert_eq!(at(closest(1), OptionSide::Ce), Err(Unresolved::NoSpot));
    assert_eq!(at(lte(i64::MAX), OptionSide::Ce), Err(Unresolved::NoSpot));
    assert!(at(gte(1), OptionSide::Ce).is_ok());
}

#[test]
fn a_straddle_width_rounds_atm_plus_or_minus_the_straddle_to_the_nearest_listed_strike() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let at = |rule| strike_position(&snapshot, &rule, OptionSide::Ce, &on_ltp());
    assert_eq!(at(width(500_000_000, Direction::Up)), Ok(7));
    assert_eq!(at(width(500_000_000, Direction::Down)), Ok(3));
    assert_eq!(at(width(1_000_000_000, Direction::Up)), Ok(9));
    assert_eq!(at(width(0, Direction::Up)), Ok(5));
    assert_eq!(
        at(width(3_000_000_000, Direction::Up)),
        Err(Unresolved::NoStrike)
    );
    assert_eq!(
        at(width(3_000_000_000, Direction::Down)),
        Err(Unresolved::NoStrike)
    );
}

#[test]
fn a_straddle_width_exactly_between_two_strikes_takes_the_lower_as_atm_does() {
    let ids = registry();
    let frame = view(&ids, date!(2026 - 10 - 19), time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let at = |ppb, direction| {
        strike_position(&snapshot, &width(ppb, direction), OptionSide::Pe, &on_ltp())
    };
    assert_eq!(at(125_000_000, Direction::Up), Ok(5));
    assert_eq!(at(125_000_001, Direction::Up), Ok(6));
    assert_eq!(at(125_000_000, Direction::Down), Ok(4));
}

#[test]
fn a_straddle_width_with_an_atm_price_unknown_is_unresolved() {
    let ids = registry();
    let zeroed = view(&ids, date!(2026 - 10 - 20), time!(09:20:00));
    let snapshot = zeroed.latest().unwrap();
    assert_eq!(
        strike_position(
            &snapshot,
            &width(500_000_000, Direction::Up),
            OptionSide::Ce,
            &on_ltp()
        ),
        Err(Unresolved::NoPrice)
    );
}

#[test]
fn a_chain_pick_counts_signed_steps_up_the_axis_from_atm_or_names_an_exact_strike() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let offset = |steps| {
        picked(ChainPick::Offset {
            steps: paise(steps),
        })
    };
    let exact = |strike| {
        picked(ChainPick::Exact {
            strike_paise: paise(strike),
        })
    };
    let at = |rule, side| strike_position(&snapshot, &rule, side, &on_ltp());
    assert_eq!(at(offset(2), OptionSide::Ce), Ok(7));
    assert_eq!(at(offset(2), OptionSide::Pe), Ok(7));
    assert_eq!(at(offset(-2), OptionSide::Pe), Ok(3));
    assert_eq!(at(offset(0), OptionSide::Ce), Ok(5));
    assert_eq!(at(offset(6), OptionSide::Ce), Err(Unresolved::NoStrike));
    assert_eq!(at(offset(-6), OptionSide::Ce), Err(Unresolved::NoStrike));
    assert_eq!(at(exact(2_490_000), OptionSide::Ce), Ok(3));
    assert_eq!(
        at(exact(2_490_001), OptionSide::Ce),
        Err(Unresolved::NotListed)
    );
}

fn delta_view<'a>(
    rates: &'a [RiskFreeRateRow],
    rows: &'a [crate::tables::SessionRow],
) -> Selecting<'a> {
    Selecting {
        price: SelectionPrice::Ltp,
        rates,
        sessions: rows,
        wing: false,
    }
}

#[test]
fn a_closest_delta_compares_a_put_s_delta_as_its_absolute_value() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let rows = sessions();
    let rates = [FIVE_AND_A_QUARTER];
    let selecting = delta_view(&rates, &rows);
    let target = |ppb| StrikeRule::ClosestDelta { target: ratio(ppb) };
    let at = |rule, side| strike_position(&snapshot, &rule, side, &selecting);
    assert_eq!(at(target(250_000_000), OptionSide::Ce), Ok(9));
    assert_eq!(at(target(250_000_000), OptionSide::Pe), Ok(1));
    assert_eq!(at(target(500_000_000), OptionSide::Ce), Ok(5));
    assert_eq!(at(target(900_000_000), OptionSide::Ce), Ok(3));
}

#[test]
fn a_delta_range_takes_the_strike_nearest_its_middle_among_those_inside_it() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let rows = sessions();
    let rates = [FIVE_AND_A_QUARTER];
    let selecting = delta_view(&rates, &rows);
    let inside = |lower, upper| StrikeRule::DeltaRange {
        lower: ratio(lower),
        upper: ratio(upper),
    };
    let at = |rule, side| strike_position(&snapshot, &rule, side, &selecting);
    assert_eq!(at(inside(300_000_000, 450_000_000), OptionSide::Ce), Ok(7));
    assert_eq!(at(inside(300_000_000, 450_000_000), OptionSide::Pe), Ok(3));
    assert_eq!(
        at(inside(900_000_000, 990_000_000), OptionSide::Ce),
        Err(Unresolved::NoStrike)
    );
}

#[test]
fn a_delta_rule_names_why_it_could_not_price_the_frame() {
    let ids = registry();
    let frame = view(&ids, DAY_1, time!(09:20:00));
    let snapshot = frame.latest().unwrap();
    let rule = StrikeRule::ClosestDelta {
        target: ratio(250_000_000),
    };
    let rows = sessions();
    let rates = [FIVE_AND_A_QUARTER];
    assert_eq!(
        strike_position(&snapshot, &rule, OptionSide::Ce, &delta_view(&[], &rows)),
        Err(Unresolved::NoRiskFreeRate)
    );
    assert_eq!(
        strike_position(&snapshot, &rule, OptionSide::Ce, &delta_view(&rates, &[])),
        Err(Unresolved::NoDelta)
    );
    assert_eq!(Unresolved::NoRiskFreeRate.name(), "no_risk_free_rate");
    assert_eq!(Unresolved::NoDelta.name(), "delta_unknown");
}
