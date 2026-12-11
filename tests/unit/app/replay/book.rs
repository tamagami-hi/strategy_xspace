use super::*;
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
    Order {
        instrument,
        security_id: None,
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
