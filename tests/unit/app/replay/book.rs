use super::*;
use ssp_core::instrument::of_day::option_key;
use time::macros::date;

const LOT: Lot = Lot {
    size: 65,
    verified: false,
    row: 1,
};

fn call(strike_paise: i64) -> Instrument {
    Instrument {
        expiry: date!(2026 - 09 - 01),
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise,
        },
    }
}

fn order(instrument: Instrument, side: Side, lots: i64) -> Order {
    let Contract::Option {
        side: chain,
        strike_paise,
    } = instrument.contract
    else {
        panic!("this file orders options");
    };
    Order {
        instrument,
        key: option_key("NIFTY", instrument.expiry, strike_paise, chain).unwrap(),
        side,
        lots,
        lot: LOT,
    }
}

#[test]
fn a_buy_against_a_short_closes_the_oldest_lots_first_and_realises_at_its_price() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Sell, 2), 10, 10_000)
        .unwrap();
    book.place(&order(strike, Side::Sell, 1), 11, 11_000)
        .unwrap();
    let placed = book.place(&order(strike, Side::Buy, 2), 12, 9_000).unwrap();
    let realised = (10_000 - 9_000) * 65 * 2;
    let closed = vec![Closed {
        leg: 1,
        lots: 2,
        realised_paise: Some(realised),
    }];
    assert_eq!(
        placed,
        Placed {
            closed,
            opened: None
        }
    );
    assert_eq!(book.legs()[0].open_lots(), 0);
    assert_eq!(book.legs()[1].open_lots(), 1);
    assert_eq!(book.realised(), Some(realised));
    let unrealised = book.unrealised(|_| Some(12_000));
    assert_eq!(unrealised, Some((11_000 - 12_000) * 65));
}

#[test]
fn an_opposite_order_larger_than_the_open_lots_opens_the_rest_on_its_own_side() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Buy, 1), 10, 5_000).unwrap();
    let placed = book
        .place(&order(strike, Side::Sell, 3), 20, 6_000)
        .unwrap();
    assert_eq!(placed.opened, Some(2));
    assert_eq!(placed.closed[0].realised_paise, Some(1_000 * 65));
    let rest = &book.legs()[1];
    assert_eq!(
        (rest.side, rest.open_lots(), rest.entry_paise),
        (Side::Sell, 2, 6_000)
    );
    assert_eq!(rest.mtm(Some(5_500)), Some(500 * 65 * 2));
}

#[test]
fn an_open_leg_with_no_price_leaves_the_unrealised_unknown_and_a_closed_one_does_not() {
    let mut book = ManualBook::default();
    let (one, two) = (call(2_450_000), call(2_500_000));
    book.place(&order(one, Side::Buy, 1), 10, 5_000).unwrap();
    book.place(&order(one, Side::Sell, 1), 11, 5_100).unwrap();
    assert_eq!(book.unrealised(|_| None), Some(0));
    book.place(&order(two, Side::Buy, 1), 12, 3_000).unwrap();
    let priced = |instrument: &Instrument| (*instrument == one).then_some(4_000);
    assert_eq!(book.unrealised(priced), None);
    assert_eq!(book.realised(), Some(100 * 65));
}

#[test]
fn a_replaced_book_numbers_its_legs_from_one() {
    let mut book = ManualBook::default();
    book.place(&order(call(2_450_000), Side::Buy, 1), 10, 5_000)
        .unwrap();
    let legs: Vec<Leg> = [7, 9]
        .map(|id| Leg {
            id,
            ..book.legs()[0].clone()
        })
        .into();
    let replaced = ManualBook::replaced(legs).unwrap();
    let ids: Vec<u16> = replaced.legs().iter().map(|leg| leg.id).collect();
    assert_eq!(ids, [1, 2]);
}

#[test]
fn a_buy_after_seeking_back_leaves_a_short_sold_later_open_and_opens_its_own_leg() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    let (ten, eleven) = (36_000, 39_600);
    book.place(&order(strike, Side::Sell, 1), eleven, 12_000)
        .unwrap();
    let placed = book
        .place(&order(strike, Side::Buy, 1), ten, 9_000)
        .unwrap();
    assert_eq!(
        placed,
        Placed {
            closed: Vec::new(),
            opened: Some(2)
        }
    );
    assert_eq!(book.legs()[0].open_lots(), 1);
    assert_eq!(book.realised(), Some(0));
}

#[test]
fn the_book_as_of_a_second_holds_only_the_legs_and_exits_placed_by_it() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Sell, 2), 100, 10_000)
        .unwrap();
    book.place(&order(strike, Side::Buy, 1), 200, 9_000)
        .unwrap();
    book.place(&order(call(2_500_000), Side::Buy, 1), 300, 4_000)
        .unwrap();
    let early = book.as_of(150);
    assert_eq!(early.legs().len(), 1);
    assert_eq!(early.legs()[0].open_lots(), 2);
    assert_eq!(early.realised(), Some(0));
    let middle = book.as_of(250);
    assert_eq!(middle.legs().len(), 1);
    assert_eq!(middle.realised(), Some(1_000 * 65));
    assert_eq!(book.as_of(300).legs().len(), 2);
    assert!(book.as_of(99).legs().is_empty());
}

#[test]
fn an_opposite_order_before_a_legs_later_exit_is_refused_naming_that_exit() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Sell, 2), 100, 10_000)
        .unwrap();
    book.place(&order(strike, Side::Buy, 2), 200, 9_000)
        .unwrap();
    let refused = book.place(&order(strike, Side::Buy, 2), 150, 9_500);
    assert_eq!(
        refused,
        Err(NotPlaced::ClosedLater {
            leg: 1,
            exit_second: 200
        })
    );
    assert_eq!(book.legs().len(), 1);
    assert_eq!(book.legs()[0].exits.len(), 1);
}

#[test]
fn an_opposite_order_after_a_legs_exit_still_opens_its_own_leg() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Sell, 2), 100, 10_000)
        .unwrap();
    book.place(&order(strike, Side::Buy, 2), 200, 9_000)
        .unwrap();
    let placed = book
        .place(&order(strike, Side::Buy, 1), 250, 9_500)
        .unwrap();
    assert_eq!(placed.opened, Some(2));
}

#[test]
fn an_undone_leg_leaves_the_book_as_if_it_was_never_placed_and_its_id_is_not_given_again() {
    let mut book = ManualBook::default();
    let (kept, undone) = (call(2_450_000), call(2_500_000));
    book.place(&order(kept, Side::Sell, 1), 10, 10_000).unwrap();
    book.place(&order(undone, Side::Buy, 2), 11, 7_000).unwrap();
    let removed = book.undo(2, 12).unwrap();
    assert_eq!((removed.id, removed.lots), (2, 2));
    assert_eq!(
        book.legs().iter().map(|leg| leg.id).collect::<Vec<_>>(),
        [1]
    );
    assert_eq!(book.realised(), Some(0));
    assert_eq!(book.unrealised(|_| Some(10_000)), Some(0));
    let placed = book.place(&order(undone, Side::Buy, 1), 13, 7_100).unwrap();
    assert_eq!(placed.opened, Some(3));
    assert_eq!(book.as_of(13).undo(3, 13).map(|leg| leg.id), Ok(3));
}

#[test]
fn an_undo_is_refused_for_a_leg_not_in_the_book_by_the_second_or_one_with_an_exit() {
    let mut book = ManualBook::default();
    let strike = call(2_450_000);
    book.place(&order(strike, Side::Sell, 2), 10, 10_000)
        .unwrap();
    book.place(&order(strike, Side::Buy, 1), 20, 9_000).unwrap();
    book.place(&order(call(2_500_000), Side::Buy, 1), 30, 5_000)
        .unwrap();
    assert_eq!(book.undo(9, 30), Err(NotUndone::NoLeg));
    assert_eq!(book.undo(2, 29), Err(NotUndone::NoLeg));
    assert_eq!(book.undo(1, 15), Err(NotUndone::Exited { exit_second: 20 }));
    assert_eq!(book.undo(1, 30), Err(NotUndone::Exited { exit_second: 20 }));
    assert_eq!(book.legs().len(), 2);
}
