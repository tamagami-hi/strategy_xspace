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
