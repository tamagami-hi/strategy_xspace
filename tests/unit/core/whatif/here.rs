use super::*;
use crate::whatif::behind::tests::RULE;
use crate::whatif::errors::Dialled;
use crate::whatif::handed::{CALL, Handed, LATER, PUT};
use crate::whatif::known::Known;

pub(crate) const FAR_PUT: Contract = Contract {
    strike: 24_600.0,
    ..PUT
};

pub(crate) fn here_by<T>(
    dialled: &dyn Dialled,
    (day, minute): (&Handed, usize),
    ask: impl Fn(Here<'_>, &Known) -> T,
) -> T {
    day.played(minute, |_, known, behind| {
        let steps = Steps {
            known,
            behind,
            dialled,
        };
        ask(Here::now(steps), known)
    })
}

pub(crate) fn here<T>(day: &Handed, minute: usize, ask: impl Fn(Here<'_>, &Known) -> T) -> T {
    here_by(&RULE, (day, minute), ask)
}

pub(crate) fn at(here: &Here<'_>, ahead: u64) -> When {
    When::At {
        second: here.second() + ahead * MINUTE,
        minutes: (ahead as f64).max(1.0),
    }
}

#[test]
fn a_cell_is_the_price_of_the_rule_at_that_level_and_time_to_the_last_bit() {
    for days_left in [0, 1, 3] {
        here(&Handed::fell(days_left), LATER, |here, _| {
            for of in [CALL, PUT, FAR_PUT] {
                for (ahead, moved) in [
                    (0, -300.0),
                    (0, 120.0),
                    (15, 0.0),
                    (60, -450.0),
                    (120, 200.0),
                ] {
                    let (index, when) = (here.index() + moved, at(&here, ahead));
                    let told = here.worth(&[of], (index, when), Volatility::AS_IT_GOES);
                    let second = here.second() + ahead * MINUTE;
                    let asked = here.steps.worth_at(of, index, second).unwrap();
                    assert_eq!(
                        told.unwrap().to_bits(),
                        asked.to_bits(),
                        "{of:?} {ahead} {moved}"
                    );
                }
            }
        });
    }
}

#[test]
fn a_straddle_is_worth_its_two_options_and_the_settlement_what_they_pay() {
    here(&Handed::fell(0), 300, |here, _| {
        let place = (here.index() - 150.0, at(&here, 30));
        let of = |legs: &[Contract]| here.worth(legs, place, Volatility::AS_IT_GOES).unwrap();
        assert_eq!(of(&[CALL, PUT]), of(&[CALL]) + of(&[PUT]));
        for (settles_at, call, put) in [
            (24_300.0, 0.0, 700.0),
            (25_000.0, 0.0, 0.0),
            (26_100.0, 1_100.0, 0.0),
        ] {
            let of = |legs: &[Contract]| {
                here.worth(legs, (settles_at, When::Settled), Volatility::AS_IT_GOES)
            };
            assert_eq!(
                [of(&[CALL]), of(&[PUT]), of(&[CALL, PUT])],
                [Ok(call), Ok(put), Ok(call + put)]
            );
        }
    });
}

#[test]
fn a_level_or_a_time_that_the_rule_was_never_measured_at_is_refused_and_a_volatility_of_ones_own_is_not()
 {
    here(&Handed::fell(1), LATER, |here, _| {
        let of = |index: f64, ahead: u64, volatility: Volatility| {
            here.worth(&[PUT], (index, at(&here, ahead)), volatility)
        };
        let now = here.index();
        assert!(of(now * 1.03, 135, Volatility::AS_IT_GOES).is_ok());
        assert_eq!(
            of(now * 1.031, 30, Volatility::AS_IT_GOES),
            Err(Untold::OutOfReach)
        );
        assert_eq!(
            of(now * 0.969, 30, Volatility::AS_IT_GOES),
            Err(Untold::OutOfReach)
        );
        assert_eq!(
            of(now, 136, Volatility::AS_IT_GOES),
            Err(Untold::NotMeasuredSoFar)
        );
        let own = Volatility::Own { yearly: 0.2 };
        assert!(of(now * 0.95, 200, own).is_ok());
    });
}

#[test]
fn a_volatility_of_ones_own_is_what_the_option_has_there_while_the_index_stands() {
    here(&Handed::fell(1), LATER, |here, _| {
        for (of, ahead) in [(PUT, 30), (FAR_PUT, 120), (CALL, 0)] {
            let own = Volatility::Own { yearly: 0.25 };
            let (when, now) = (at(&here, ahead), here.index());
            assert!((here.yearly(of.strike, when, own).unwrap() - 0.25).abs() < 1e-12);
            let to = here.moment(now, here.second() + ahead * MINUTE);
            let forward = here.cut.forward;
            let plain =
                crate::greeks::black76(of.side, forward, of.strike, to.years, to.rate, 0.25);
            let told = here.worth(&[of], (now, when), own).unwrap();
            assert!((told - plain.unwrap().price).abs() < 1e-6, "{told}");
        }
    });
}

#[test]
fn the_smile_rides_along_with_the_index_under_a_volatility_of_ones_own() {
    here(&Handed::fell(1), LATER, |here, _| {
        let own = Volatility::Own { yearly: 0.25 };
        let (now, when) = (here.index(), at(&here, 60));
        let there = |strike: f64, index: f64| {
            let to = here.moment(index, here.second() + 60 * MINUTE);
            here.sigma(strike, (to, 60.0), own).unwrap()
        };
        assert!(here.cut.tilt < 0.0);
        assert!(there(25_000.0, now + 300.0) > there(25_000.0, now));
        assert!(there(25_000.0, now - 300.0) < there(25_000.0, now));
        let _ = when;
    });
}

#[test]
fn twice_the_volatility_is_twice_that_of_the_rule_at_every_place() {
    here(&Handed::fell(1), LATER, |here, _| {
        let when = at(&here, 30);
        let of = |times: f64| {
            here.yearly(PUT.strike, when, Volatility::ByTheRule { times })
                .unwrap()
        };
        assert!((of(2.0) - 2.0 * of(1.0)).abs() < 1e-12);
        let place = (here.index() - 200.0, when);
        let worth = |times: f64| {
            here.worth(&[PUT], place, Volatility::ByTheRule { times })
                .unwrap()
        };
        assert!(worth(0.8) < worth(1.0) && worth(1.0) < worth(2.0));
    });
}

#[test]
fn the_way_of_the_index_time_and_volatility_add_up_to_what_changed() {
    for days_left in [0, 1] {
        here(&Handed::fell(days_left), 250, |here, _| {
            let places = [
                (here.index() - 250.0, at(&here, 0)),
                (here.index() + 180.0, at(&here, 60)),
                (here.index(), at(&here, 90)),
                (here.index() - 90.0, When::Settled),
            ];
            for legs in [&[PUT][..], &[CALL], &[CALL, PUT]] {
                let now = here.worth_now(legs).unwrap();
                for place in places {
                    for volatility in [Volatility::AS_IT_GOES, Volatility::Own { yearly: 0.3 }] {
                        let worth = here.worth(legs, place, volatility).unwrap();
                        let Parts {
                            index,
                            time,
                            volatility,
                        } = here.parts(legs, place, volatility).unwrap();
                        assert!(
                            (index + time + volatility - (worth - now)).abs() < 1e-6,
                            "{place:?}"
                        );
                    }
                }
            }
            let still = here
                .parts(&[CALL, PUT], places[2], Volatility::AS_IT_GOES)
                .unwrap();
            assert!(still.time < 0.0 && still.index.abs() < 1e-6);
        });
    }
}
