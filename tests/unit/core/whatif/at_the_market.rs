use super::*;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::here::tests::here;

const BOTH: [Contract; 2] = [CALL, PUT];

fn worth(here: &Here<'_>, legs: &[Contract]) -> f64 {
    here.worth_now(legs).unwrap()
}

fn traded(here: &Here<'_>, legs: &[Contract], dearer: i64) -> Trade {
    let tick = |price: f64| (price * 20.0).round() as i64 * 5;
    let each = legs.iter();
    let each = each.map(|leg| Some(tick(worth(here, &[*leg])) + dearer));
    Trade::of(each).unwrap()
}

fn costs(market: &Market<'_>, legs: &[Contract], trade: Trade) {
    let worth = |legs| worth(&market.here, legs) * PAISE;
    let near = |worth: f64, paise: i64| (worth - paise as f64).abs() < 1e-4;
    assert!(near(worth(legs), trade.paise), "{trade:?}");
    assert!(near(worth(&legs[..1]), trade.first_paise), "{trade:?}");
    let paise = Some(trade.paise);
    assert_eq!((market.price, market.traded), (paise, paise));
}

fn beyond_every_volatility(legs: &[Contract]) -> Trade {
    Trade::of(legs.iter().map(|_| Some(2_000_000))).unwrap()
}

#[test]
fn it_begins_at_the_last_trade_and_by_the_rule_where_none_can_be_right() {
    for legs in [&BOTH[..], &[CALL], &[PUT]] {
        for dearer in [-150, 0, 400] {
            here(&Handed::fell(1), LATER, |now, _| {
                let trade = traded(&now, legs, dearer);
                costs(&now.at_the_market(legs, (Some(trade), None)), legs, trade);
            });
        }
        for trade in [None, Some(beyond_every_volatility(legs))] {
            here(&Handed::fell(1), LATER, |now, known| {
                let ruled = worth(&now, legs);
                let market = now.at_the_market(legs, (trade, None));
                assert_eq!(worth(&market.here, legs), ruled);
                let its = trade.map(|trade| trade.paise);
                assert_eq!((market.price, market.traded), (None, its));
                assert_eq!(market.here.second(), known.second());
            });
        }
    }
}

#[test]
fn a_later_second_stands_where_the_index_does_and_costs_what_it_last_traded_at() {
    here(&Handed::fell(1), LATER, |now, known| {
        let last = Last {
            index: now.index() - 41.35,
            second: known.second() + 23,
            trade: Some(traded(&now, &BOTH, -300)),
        };
        let trade = Some(traded(&now, &BOTH, 350));
        let market = now.at_the_market(&BOTH, (trade, Some(last)));
        costs(&market, &BOTH, last.trade.unwrap());
        let place = (market.here.index(), market.here.second());
        assert_eq!(place, (last.index, last.second));
    });
}

#[test]
fn without_a_trade_that_fits_a_later_second_is_reached_by_the_rule_from_the_picture_s_trade() {
    for trade in [None, Some(beyond_every_volatility(&BOTH))] {
        here(&Handed::fell(1), LATER, |now, known| {
            let first = traded(&now, &BOTH, 450);
            let last = Last {
                index: now.index() + 60.0,
                second: known.second() + 41,
                trade,
            };
            let begun = now.traded_at(&BOTH, first).unwrap();
            let wanted = begun.standing_on((last.index, last.second), false);
            let wanted = worth(&wanted.unwrap(), &BOTH);
            let market = now.at_the_market(&BOTH, (Some(first), Some(last)));
            assert_eq!(worth(&market.here, &BOTH), wanted);
            let its = trade.map(|trade| trade.paise);
            assert_eq!((market.price, market.traded), (None, its));
            assert_eq!(market.here.second(), last.second);
        });
    }
}

#[test]
fn where_part_of_the_settlement_is_known_it_stays_at_the_picture() {
    here(&Handed::fell(0), 360, |now, known| {
        let ruled = worth(&now, &BOTH);
        let last = Last {
            index: now.index() + 10.0,
            second: known.second() + 20,
            trade: Some(traded(&now, &BOTH, 0)),
        };
        let market = now.at_the_market(&BOTH, (None, Some(last)));
        assert_eq!((market.here.second(), market.price), (known.second(), None));
        assert_eq!(worth(&market.here, &BOTH), ruled);
    });
}

fn quotes(known: &Known, ago: Option<u64>) -> Quotes {
    let second = known.second() + 30;
    let quote = |last: i64| {
        Some(Quote {
            last: Some(last),
            heard: ago.map(|ago| second - ago),
        })
    };
    Quotes {
        expiry: known.day().expiry,
        second,
        index: Some(2_486_015),
        vix: Some(1_250),
        strikes: vec![
            (2_495_000, [quote(9_000), quote(20_000)]),
            (2_500_000, [quote(7_000), quote(22_000)]),
            (2_505_000, [quote(5_000), None]),
        ],
    }
}

#[test]
fn the_last_prices_are_those_of_its_own_strikes_heard_within_the_minute() {
    here(&Handed::fell(1), LATER, |_, known| {
        let last = |ago, legs: &[Contract]| Last::of(&quotes(known, ago), known, legs).unwrap();
        for ago in [None, Some(0), Some(59)] {
            let both = last(ago, &BOTH);
            let trade = Trade {
                paise: 29_000,
                first_paise: 7_000,
            };
            assert_eq!((both.index, both.trade), (24_860.15, Some(trade)));
            assert_eq!(both.second, known.second() + 30);
        }
        let its = |ago, leg: Contract| last(ago, &[leg]).trade.map(|trade| trade.paise);
        assert_eq!(last(Some(60), &BOTH).trade, None);
        assert_eq!(its(None, CALL), Some(7_000));
        let other = |strike| Contract { strike, ..PUT };
        assert_eq!(its(None, other(24_950.0)), Some(20_000));
        for silent in [25_050.0, 25_100.0] {
            assert_eq!(its(None, other(silent)), None);
        }
    });
}

#[test]
fn prices_of_another_time_another_expiry_or_without_the_index_are_not_the_last() {
    here(&Handed::fell(1), LATER, |_, known| {
        let is_told = |changed: &dyn Fn(&mut Quotes)| {
            let mut held = quotes(known, None);
            changed(&mut held);
            Last::of(&held, known, &BOTH).is_some()
        };
        let close = known.hours().close;
        assert!(is_told(&|held| held.second = known.second() + 1));
        assert!(is_told(&|held| held.second = close - 1));
        assert!(!is_told(&|held| held.second = known.second()));
        assert!(!is_told(&|held| held.second = close));
        assert!(!is_told(&|held| held.second += 86_400));
        assert!(!is_told(
            &|held| held.expiry = held.expiry.next_day().unwrap()
        ));
        assert!(!is_told(&|held| held.index = None));
    });
}

#[test]
fn a_last_price_above_the_highest_is_the_highest_once_half_past_nine_is_past() {
    let reached = |paise, second| Some(Reached { paise, second });
    let seen = Seen {
        now: None,
        highest: reached(500, 1_000),
        higher_before: reached(700, 890),
    };
    let last = |price: Option<i64>, second| Last {
        index: 1.0,
        second,
        trade: Trade::of([price]),
    };
    let and = |price, second| seen.and(last(price, second), 900);
    for unchanged in [and(None, 2_000), and(Some(500), 2_000), and(Some(600), 900)] {
        assert_eq!(unchanged, seen);
    }
    let higher = and(Some(600), 2_000);
    assert_eq!(higher.highest, reached(600, 2_000));
    assert_eq!(higher.higher_before, seen.higher_before);
    assert_eq!(and(Some(700), 2_000).higher_before, None);
    let first = Seen::default().and(last(Some(5), 901), 900);
    assert_eq!(first.highest, reached(5, 901));
}
