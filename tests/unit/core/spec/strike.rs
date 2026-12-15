use super::*;
use crate::archive::chain::columns::{PriceField, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named};
use crate::clock::unix_second;
use crate::registry::log::read_log;
use crate::registry::table::Registry;
use crate::spec::document::Selection;
use crate::spec::values::ParamOr;
use crate::view::View;
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

fn registry() -> Registry {
    let golden = fixtures().join("registry").join("registry.v1.sensex.log");
    read_log(&std::fs::read(golden).unwrap()).registry
}

fn view<'r>(ids: &'r Registry, underlying: &str, date: Date, at: time::Time) -> View<'r> {
    let day = DayColumns::open(
        &fixtures().join("archive"),
        named(underlying),
        date,
        &WIRE_ORDER,
    )
    .unwrap();
    let mut view = View::new(Arc::new(day), ids);
    view.advance(unix_second(date, at));
    view
}

const SELECTING: Selecting<'static> = Selecting {
    price: SelectionPrice::Ltp,
    rates: &[],
    sessions: &[],
    wing: false,
};

fn by_type(selection: Selection) -> StrikeRule {
    StrikeRule::StrikeType { selection }
}

fn exact(strike_paise: i64) -> StrikeRule {
    StrikeRule::ExactStrike {
        strike_paise: ParamOr::Literal(strike_paise),
    }
}

#[test]
fn atm_is_the_listed_strike_nearest_the_spot_and_itm_and_otm_count_listed_strikes_from_it() {
    let ids = registry();
    let nifty = view(&ids, "NIFTY", date!(2026 - 10 - 29), time!(09:15:00));
    let snapshot = nifty.latest().unwrap();
    let at = |rule: &StrikeRule, side| strike_position(&snapshot, rule, side, &SELECTING);
    use OptionSide::{Ce, Pe};
    use Selection::{Atm, Itm, Otm};
    assert_eq!(snapshot.strikes()[21], 2_455_000);
    assert_eq!(
        (at(&by_type(Atm), Ce), at(&by_type(Atm), Pe)),
        (Ok(21), Ok(21))
    );
    assert_eq!(
        (at(&by_type(Itm(1)), Ce), at(&by_type(Itm(1)), Pe)),
        (Ok(20), Ok(22))
    );
    assert_eq!(
        (at(&by_type(Otm(2)), Ce), at(&by_type(Otm(2)), Pe)),
        (Ok(23), Ok(19))
    );
    assert_eq!(
        (at(&by_type(Itm(20)), Ce), at(&by_type(Otm(20)), Ce)),
        (Ok(1), Ok(41))
    );
    assert_eq!(at(&exact(2_500_000), Pe), Ok(30));
    assert_eq!(at(&exact(2_500_010), Ce), Err(Unresolved::NotListed));
    let past_the_top = u8::try_from(snapshot.strikes().len() - 21).unwrap();
    assert_eq!(
        (at(&by_type(Itm(22)), Ce), at(&by_type(Otm(22)), Pe)),
        (Err(Unresolved::NoStrike), Err(Unresolved::NoStrike))
    );
    assert_eq!(
        at(&by_type(Otm(past_the_top - 1)), Ce),
        Ok(snapshot.strikes().len() - 1)
    );
    assert_eq!(
        at(&by_type(Otm(past_the_top)), Ce),
        Err(Unresolved::NoStrike)
    );
}

#[test]
fn a_spot_more_than_half_a_strike_gap_beyond_the_axis_leaves_every_atm_rule_unresolved() {
    let ids = registry();
    let bank = view(&ids, "BANKNIFTY", date!(2026 - 09 - 01), time!(09:15:00));
    let snapshot = bank.latest().unwrap();
    let at = |rule: &StrikeRule, side| strike_position(&snapshot, rule, side, &SELECTING);
    use OptionSide::{Ce, Pe};
    use Selection::{Atm, Itm, Otm};
    assert!(snapshot.spot().unwrap() < snapshot.strikes()[0]);
    for (rule, side) in [
        (by_type(Atm), Ce),
        (by_type(Itm(1)), Pe),
        (by_type(Otm(6)), Ce),
    ] {
        assert_eq!(at(&rule, side), Err(Unresolved::AtmOffAxis));
    }
    assert_eq!(Unresolved::AtmOffAxis.name(), "atm_off_axis");
    assert_eq!(at(&exact(snapshot.strikes()[0]), Ce), Ok(0));
}

#[test]
fn a_frame_with_no_spot_resolves_no_strike_rule_but_an_exact_strike() {
    let ids = registry();
    let zero_spot = view(&ids, "NIFTY", date!(2026 - 09 - 01), time!(09:15:03));
    let snapshot = zero_spot.latest().unwrap();
    assert_eq!(snapshot.spot(), None);
    assert_eq!(
        strike_position(
            &snapshot,
            &by_type(Selection::Atm),
            OptionSide::Ce,
            &SELECTING
        ),
        Err(Unresolved::NoSpot)
    );
    assert_eq!(
        strike_position(&snapshot, &exact(2_460_000), OptionSide::Ce, &SELECTING),
        Ok(2)
    );
}

#[test]
fn the_selection_price_is_the_ltp_or_the_mid_of_a_known_bid_and_ask() {
    let ids = registry();
    let nifty = view(&ids, "NIFTY", date!(2026 - 10 - 29), time!(09:15:00));
    let snapshot = nifty.latest().unwrap();
    assert_eq!(
        selection_price(&snapshot, Side::Call, 21, SelectionPrice::Ltp),
        Some(2_455_100)
    );
    assert_eq!(
        selection_price(&snapshot, Side::Put, 21, SelectionPrice::Ltp),
        Some(2_455_101)
    );
    assert_eq!(
        selection_price(&snapshot, Side::Call, 21, SelectionPrice::Mid),
        Some(2_455_115)
    );
    let zero_bid = view(&ids, "NIFTY", date!(2026 - 09 - 01), time!(09:15:10));
    let snapshot = zero_bid.latest().unwrap();
    assert_eq!(snapshot.price(Side::Put, PriceField::Bid, 4), None);
    assert_eq!(
        selection_price(&snapshot, Side::Put, 4, SelectionPrice::Mid),
        None
    );
    assert!(selection_price(&snapshot, Side::Put, 4, SelectionPrice::Ltp).is_some());
    assert_eq!(chain_side(OptionSide::Pe), Side::Put);
    assert_eq!(Unresolved::NoLotSize.name(), "lot_size_unknown");
}
