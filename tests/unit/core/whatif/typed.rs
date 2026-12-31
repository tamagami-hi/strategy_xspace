use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::between::tests::ByMinutes;
use crate::whatif::cut::{Prices, cut};
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::here::When;
use crate::whatif::here::tests::{FAR_PUT, at, here, here_by};

const RULED: Volatility = Volatility::AS_IT_GOES;

#[test]
fn the_price_of_now_typed_changes_nothing() {
    here(&Handed::fell(1), LATER, |now, _| {
        let price = now.worth_now(&[CALL, PUT]).unwrap();
        let (own, when) = (now.yearly_now(PUT.strike).unwrap(), at(&now, 30));
        let place = (now.index() - 130.0, when);
        let cell = now.worth(&[FAR_PUT], place, RULED).unwrap();
        let typed = now.costing(&[CALL, PUT], price).unwrap();
        assert!((typed.yearly_now(PUT.strike).unwrap() - own).abs() < 1e-9);
        assert!((typed.worth(&[FAR_PUT], place, RULED).unwrap() - cell).abs() < 1e-6);
    });
}

#[test]
fn another_price_moves_the_whole_smile_until_it_goes_through_it() {
    for legs in [&[PUT][..], &[CALL], &[CALL, PUT]] {
        here(&Handed::fell(0), 250, |now, _| {
            let price = now.worth_now(legs).unwrap() + 25.0;
            let before = [24_600.0, 25_000.0].map(|strike| now.yearly_now(strike).unwrap());
            let typed = now.costing(legs, price).unwrap();
            assert!((typed.worth_now(legs).unwrap() - price).abs() < 1e-6);
            let after = [24_600.0, 25_000.0].map(|strike| typed.yearly_now(strike).unwrap());
            let [far, near] = [after[0] / before[0], after[1] / before[1]];
            assert!(near > 1.0 && (far - near).abs() < 1e-9, "{far} {near}");
        });
    }
}

#[test]
fn the_smile_through_a_typed_price_or_at_a_typed_place_is_the_one_that_its_own_prices_would_give() {
    here(&Handed::fell(1), LATER, |now, known| {
        let index = now.index() - 150.0;
        let place = (index, now.second() + 45 * MINUTE);
        let dearer = now.worth_now(&[CALL, PUT]).unwrap() + 40.0;
        for typed in [
            now.costing(&[CALL, PUT], dearer).unwrap(),
            now.standing_on(place, false).unwrap(),
        ] {
            let of = |side: Side| {
                let worth = |strike: &f64| {
                    let leg = Contract {
                        side,
                        strike: *strike,
                    };
                    typed.worth_now(&[leg]).ok()
                };
                known.prices().strikes.iter().map(worth).collect()
            };
            let its = Prices {
                strikes: known.prices().strikes.clone(),
                calls: of(Side::Call),
                puts: of(Side::Put),
            };
            let read = cut(&its, typed.cut.moment).unwrap();
            let near = |one: f64, other: f64| (one / other - 1.0).abs() < 1e-4;
            assert!(near(typed.cut.forward, read.forward));
            assert!(near(typed.cut.height, read.height));
            assert!(
                near(typed.cut.tilt, read.tilt),
                "{} {}",
                typed.cut.tilt,
                read.tilt
            );
            assert!((typed.cut.curve.unwrap() - read.curve.unwrap()).abs() < 1e-7);
        }
    });
}

#[test]
fn a_trade_in_the_money_says_where_the_index_stands_and_not_how_lively_it_is() {
    let trade = |price: f64| Trade::of([Some((price * 100.0).round() as i64)]).unwrap();
    here(&Handed::fell(1), LATER, |now, _| {
        assert!(PUT.strike > now.cut.forward + 100.0);
        let (own, at_once) = (now.worth_now(&[PUT]).unwrap(), PUT.strike - now.cut.forward);
        let smile = |here: &Here<'_>| (here.cut.height, here.cut.tilt, here.cut.curve);
        let far = now.worth_now(&[FAR_PUT]).unwrap();
        for price in [own + 3.0, own - 1.0, at_once - 4.0] {
            let traded = now.traded_at(&[PUT], trade(price)).unwrap();
            let gap = price - own;
            let found = traded.worth_now(&[PUT]).unwrap();
            assert!((found - price).abs() < 0.006, "{found} {price}");
            assert_eq!(smile(&traded), smile(&now));
            let moved = traded.worth_now(&[FAR_PUT]).unwrap() - far;
            assert!(moved * gap > 0.0 && moved.abs() < gap.abs() / 2.0);
        }
        let refused = now.costing(&[PUT], at_once - 4.0);
        assert_eq!(refused.err(), Some(Untold::LessThanItPays));
    });
}

#[test]
fn a_trade_out_of_the_money_moves_the_whole_smile_as_a_typed_price_does() {
    here(&Handed::fell(1), LATER, |now, _| {
        let paise = (now.worth_now(&[CALL]).unwrap() * 100.0) as i64 + 700;
        let traded = Trade::of([Some(paise)]).unwrap();
        let traded = now.traded_at(&[CALL], traded).unwrap();
        let typed = now.costing(&[CALL], paise as f64 / 100.0).unwrap();
        for strike in [24_600.0, 25_000.0] {
            assert_eq!(traded.yearly_now(strike), typed.yearly_now(strike));
        }
    });
}

#[test]
fn the_two_trades_of_a_straddle_are_both_met_whichever_stands_first() {
    here(&Handed::fell(1), LATER, |now, _| {
        for legs in [[CALL, PUT], [PUT, CALL]] {
            for dearer in [[900, 900], [-400, 650], [0, -30]] {
                let own = |leg: Contract| (now.worth_now(&[leg]).unwrap() * 100.0) as i64;
                let paise = [own(legs[0]) + dearer[0], own(legs[1]) + dearer[1]];
                let traded = Trade::of(paise.map(Some)).unwrap();
                assert_eq!(traded.paise, paise[0] + paise[1]);
                let traded = now.traded_at(&legs, traded).unwrap();
                for (leg, paise) in legs.into_iter().zip(paise) {
                    let found = traded.worth_now(&[leg]).unwrap() * 100.0;
                    assert!((found - paise as f64).abs() < 1e-3, "{found} {paise}");
                }
            }
        }
    });
}

#[test]
fn a_leg_that_did_not_trade_makes_no_trade() {
    assert_eq!(Trade::of([Some(5), None]), None);
    assert_eq!(Trade::of([]), None);
}

#[test]
fn a_price_that_no_volatility_gives_is_refused_and_says_why() {
    let of = |price: f64| {
        here(&Handed::fell(1), LATER, |now, _| {
            now.costing(&[PUT], price).err()
        })
    };
    assert_eq!(of(100.0), Some(Untold::LessThanItPays));
    assert_eq!(of(24_999.0), Some(Untold::NoVolatilityFits));
    assert_eq!(of(200.0), None);
    assert_eq!(Untold::LessThanItPays.name(), "less_than_it_pays_at_once");
    assert_eq!(Untold::NoVolatilityFits.name(), "no_volatility_fits");
}

#[test]
fn from_another_level_and_time_every_option_begins_at_the_price_that_the_cell_there_tells() {
    let day = Handed::fell(1);
    for (moved, ahead) in [(-150.0, 45), (200.0, 90), (120.0, 0)] {
        let cell = |of: Contract| {
            here_by(&ByMinutes, (&day, LATER), |now, _| {
                let when = When::At {
                    second: now.second() + ahead * MINUTE,
                    minutes: (ahead as f64).max(A_QUARTER),
                };
                now.worth(&[of], (now.index() + moved, when), RULED)
                    .unwrap()
            })
        };
        for of in [PUT, CALL, FAR_PUT] {
            let begins = here_by(&ByMinutes, (&day, LATER), |now, _| {
                let place = (now.index() + moved, now.second() + ahead * MINUTE);
                let there = now.standing_on(place, false).unwrap();
                assert_eq!((there.index(), there.second()), place);
                there.worth_now(&[of]).unwrap()
            });
            assert!((begins - cell(of)).abs() < 1e-6, "{of:?} {begins}");
        }
    }
}

#[test]
fn a_place_beyond_the_rule_s_reach_needs_a_price_and_with_one_it_stands_anywhere() {
    let day = Handed::fell(1);
    let of = |moved: f64, ahead: i64, has_a_price: bool| {
        here(&day, LATER, |now, _| {
            let second = now.second().saturating_add_signed(ahead * MINUTE as i64);
            let there = now.standing_on((now.index() + moved, second), has_a_price)?;
            there.costing(&[CALL, PUT], 900.0)?.worth_now(&[CALL, PUT])
        })
    };
    assert_eq!(of(0.0, 136, false), Err(Untold::NotMeasuredSoFar));
    assert_eq!(of(800.0, 30, false), Err(Untold::OutOfReach));
    assert_eq!(of(0.0, -20, false), Err(Untold::NotMeasuredSoFar));
    for (moved, ahead) in [(0.0, 200), (800.0, 30), (0.0, -20)] {
        assert!((of(moved, ahead, true).unwrap() - 900.0).abs() < 1e-6);
    }
}

#[test]
fn once_a_part_of_the_settlement_is_known_no_other_time_can_be_typed() {
    here(&Handed::fell(0), 360, |now, _| {
        let there = (now.index(), now.second() + 5 * MINUTE);
        assert_eq!(
            now.standing_on(there, true).err(),
            Some(Untold::PartOfTheSettlementIsKnown)
        );
    });
    here(&Handed::fell(0), 360, |now, _| {
        let there = (now.index() + 20.0, now.second());
        assert!(now.standing_on(there, false).is_ok());
    });
}
