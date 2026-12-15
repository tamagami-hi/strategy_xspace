use super::*;
use crate::replay::book::Contract;
use serde_json::json;
use ssp_core::archive::chain::columns::Side as ChainSide;
use time::macros::date;

fn ordered(lots: i64) -> Ordered {
    Ordered {
        instrument: Instrument {
            expiry: date!(2026 - 09 - 01),
            contract: Contract::Option {
                side: ChainSide::Call,
                strike_paise: 2_500_000,
            },
        },
        side: Side::Sell,
        lots,
        second: Some(10),
    }
}

#[test]
fn a_key_answers_its_first_fill_without_the_book_and_refuses_another_order() {
    let mut keyed = KeyedOrders::default();
    let key = Uuid::from_u128(7);
    assert!(matches!(keyed.seen(key, &ordered(1), 10), Seen::New));
    let fill = json!({"price_paise": 10_170, "book": {"legs": [1]}});
    keyed.keep(key, ordered(1), 10, &Ok(fill));
    match keyed.seen(key, &ordered(1), 10) {
        Seen::Repeated(answer) => assert_eq!(answer, json!({"price_paise": 10_170})),
        _ => panic!("the key's first fill is not kept"),
    }
    assert!(matches!(keyed.seen(key, &ordered(2), 10), Seen::Reused));
}

#[test]
fn a_refused_order_s_key_is_not_kept_so_it_can_be_retried() {
    let mut keyed = KeyedOrders::default();
    let key = Uuid::from_u128(8);
    keyed.keep(key, ordered(1), 10, &Err(Refusal::BookFull));
    assert!(matches!(keyed.seen(key, &ordered(1), 10), Seen::New));
    assert!(matches!(keyed.seen(key, &ordered(2), 10), Seen::New));
}

#[test]
fn a_kept_fill_after_the_replay_s_second_is_hidden_until_the_replay_reaches_it() {
    let mut keyed = KeyedOrders::default();
    let key = Uuid::from_u128(9);
    keyed.keep(key, ordered(1), 15, &Ok(json!({"price_paise": 10_170})));
    assert!(matches!(
        keyed.seen(key, &ordered(1), 14),
        Seen::Hidden { filled: 15 }
    ));
    assert!(matches!(keyed.seen(key, &ordered(2), 14), Seen::Reused));
    assert!(matches!(
        keyed.seen(key, &ordered(1), 15),
        Seen::Repeated(_)
    ));
}
