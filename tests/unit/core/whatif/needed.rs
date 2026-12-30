use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::here::tests::{FAR_PUT, at, here};
use crate::whatif::peak::Peaks;
use crate::whatif::spot::MINUTE;

const RULED: Volatility = Volatility::AS_IT_GOES;

fn paise(rupees: f64) -> i64 {
    (rupees * 100.0).round() as i64
}

#[test]
fn at_this_minute_it_is_the_level_that_the_peak_names() {
    for (day, minute, of) in [
        (Handed::fell(1), LATER, PUT),
        (Handed::fell(0), LATER, FAR_PUT),
        (Handed::rose(), LATER, CALL),
    ] {
        day.played(minute, |played, known, behind| {
            let peak = Peaks::read(played, known, behind, &RULE).of(&[of]).unwrap();
            let steps = crate::whatif::steps::Steps {
                known,
                behind,
                dialled: &RULE,
            };
            let when = When::At {
                second: known.second(),
                minutes: ((known.second() - peak.highest.second) / MINUTE) as f64,
            };
            let wanted = peak.highest.paise as f64 / 100.0;
            let level = Here::now(steps).needs(&[of], wanted, (when, RULED), peak.way);
            assert_eq!(paise(level.unwrap()), peak.again.unwrap().level_paise);
        });
    }
}

#[test]
fn the_level_priced_again_gives_the_wanted_price_back_and_moves_away_with_time() {
    let near = Contract {
        strike: FAR_PUT.strike,
        ..CALL
    };
    here(&Handed::fell(0), 250, |here, _| {
        for legs in [&[FAR_PUT][..], &[near], &[near, FAR_PUT]] {
            let wanted = here.worth_now(legs).unwrap() + 40.0;
            for way in ways_of(legs) {
                let mut before = 0.0;
                for ahead in [0, 30, 60, 90] {
                    let when = at(&here, ahead);
                    let level = here.needs(legs, wanted, (when, RULED), way).unwrap();
                    let worth = here.worth(legs, (level, when), RULED).unwrap();
                    assert!((worth - wanted).abs() < 1e-6, "{ahead} {worth} {wanted}");
                    let away = (level - here.index()).abs();
                    assert!(away > before, "{ahead} {away} {before}");
                    assert_eq!(Way::of(here.index(), level), way);
                    before = away;
                }
            }
        }
    });
}

#[test]
fn a_price_below_that_of_now_lies_on_the_other_side_of_the_index() {
    here(&Handed::fell(1), LATER, |here, _| {
        let when = at(&here, 15);
        for (of, other) in [(PUT, Way::Rise), (CALL, Way::Fall)] {
            let wanted = here.worth_now(&[of]).unwrap() * 0.7;
            let level = here
                .needs(&[of], wanted, (when, RULED), lifts(of.side))
                .unwrap();
            assert_eq!(Way::of(here.index(), level), other);
            let worth = here.worth(&[of], (level, when), RULED).unwrap();
            assert!((worth - wanted).abs() < 1e-6);
        }
    });
}

#[test]
fn a_straddle_worth_more_than_that_at_every_level_and_one_that_never_gets_there_say_so() {
    here(&Handed::fell(1), LATER, |here, _| {
        let (both, when) = ([CALL, PUT], at(&here, 30));
        let of = |wanted: f64, way: Way| here.needs(&both, wanted, (when, RULED), way);
        for way in Way::ALL {
            assert_eq!(of(10.0, way), Err(Untold::AtEveryLevel));
            assert_eq!(of(3_000.0, way), Err(Untold::OutOfReach));
        }
        let far = [Contract {
            strike: 22_000.0,
            ..PUT
        }];
        assert_eq!(
            here.needs(&far, 50.0, (when, RULED), Way::Fall),
            Err(Untold::OutOfReach)
        );
        let deep = [Contract {
            strike: 22_000.0,
            ..CALL
        }];
        assert_eq!(
            here.needs(&deep, 50.0, (when, RULED), Way::Rise),
            Err(Untold::OutOfReach)
        );
    });
}

#[test]
fn at_the_settlement_it_is_the_strike_and_the_wanted_price() {
    here(&Handed::fell(0), 300, |here, _| {
        let of = |legs: &[Contract], way: Way| here.needs(legs, 120.0, (When::Settled, RULED), way);
        assert_eq!(of(&[PUT], Way::Fall), Ok(24_880.0));
        assert_eq!(of(&[CALL], Way::Rise), Ok(25_120.0));
        assert_eq!(
            [of(&[CALL, PUT], Way::Fall), of(&[CALL, PUT], Way::Rise)],
            [Ok(24_880.0), Ok(25_120.0)]
        );
        assert_eq!(of(&[PUT], Way::Rise), Err(Untold::NoPrice));
        let to_the_paisa = here.needs(&[CALL, PUT], 308.1, (When::Settled, RULED), Way::Fall);
        assert_eq!(to_the_paisa, Ok(25_000.0 - 308.1));
        let more_than_its_strike = here.needs(&[PUT], 25_100.0, (When::Settled, RULED), Way::Fall);
        assert_eq!(more_than_its_strike, Err(Untold::OutOfReach));
    });
}
