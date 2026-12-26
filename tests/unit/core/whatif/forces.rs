use super::*;
use crate::archive::chain::columns::Side;

const PUT: Side = Side::Put;
const CALL: Side = Side::Call;
const RATE: f64 = 0.065;

fn whole(index: f64, tau: f64, days: f64) -> Moment {
    Moment {
        tau,
        years: days / 365.0,
        rate: RATE,
        index,
        settling: Settling::Whole,
    }
}

fn averaging(index: f64, (tau, days): (f64, f64), (left, mean): (f64, f64)) -> Moment {
    Moment {
        settling: Settling::Part { left, mean },
        ..whole(index, tau, days)
    }
}

fn stand(moment: Moment, gap: f64, height: f64, beside: f64) -> Stand {
    Stand {
        moment,
        gap,
        height,
        beside,
    }
}

fn of(side: Side, strike: f64) -> Contract {
    Contract { side, strike }
}

fn a_long_step() -> [Stand; 2] {
    [
        stand(whole(24_700.0, 1.30, 1.25), 1.0004, 0.0095, 0.0003),
        stand(whole(24_790.0, 1.18, 1.21), 1.0005, 0.0089, 0.0002),
    ]
}

fn a_minute() -> [Stand; 2] {
    let [then, _] = a_long_step();
    let now = whole(24_712.0, 1.296, 1.2481);
    [then, stand(now, 1.00042, 0.00947, 0.00029)]
}

fn a_minute_of_the_average() -> [Stand; 2] {
    let then = averaging(24_700.0, (0.05, 0.0104), (0.5, 24_650.0));
    let mean = (24_650.0 * 15.0 + 24_720.0) / 16.0;
    let now = averaging(24_720.0, (0.044, 0.0097), (14.0 / 30.0, mean));
    [
        stand(then, 1.0002, 0.0095, 0.0003),
        stand(now, 1.0002, 0.0094, 0.0003),
    ]
}

fn into_the_average() -> [Stand; 2] {
    let then = whole(24_700.0, 0.09, 0.0208);
    let mean = (24_690.0 + 24_730.0 + 24_720.0) / 3.0;
    let now = averaging(24_720.0, (0.07, 0.0187), (0.9, mean));
    [then, now].map(|moment| stand(moment, 1.0, 0.0095, 0.0))
}

fn parts(shares: &Shares) -> [f64; 5] {
    [
        shares.index,
        shares.time,
        shares.volatility,
        shares.smile,
        shares.futures_gap,
    ]
}

fn price(of: Contract, at: &Stand) -> f64 {
    let premiums = Premiums::of(&at.moment, at.moment.index * at.gap, of.side, of.strike);
    premiums.at(at.height + at.beside).unwrap()
}

fn near(found: f64, by_hand: f64, within: f64) {
    assert!((found - by_hand).abs() < within, "{found} for {by_hand}");
}

struct Worked {
    of: Contract,
    step: [Stand; 2],
    prices: [f64; 2],
    parts: [f64; 5],
    gamma: f64,
    over_every_order: [f64; 5],
}

fn worked() -> [Worked; 7] {
    let [long, minute, average, into] = [
        a_long_step(),
        a_minute(),
        a_minute_of_the_average(),
        into_the_average(),
    ];
    [
        Worked {
            of: of(PUT, 24_800.0),
            step: long,
            prices: [161.17835, 96.59187],
            parts: [-50.81836, -4.88927, -6.42136, -1.07231, -1.38519],
            gamma: 6.05859,
            over_every_order: [-50.82046, -4.89042, -6.41440, -1.06955, -1.39166],
        },
        Worked {
            of: of(CALL, 24_800.0),
            step: long,
            prices: [71.07841, 98.98635],
            parts: [39.20242, -4.88958, -6.42136, -1.07231, 1.08877],
            gamma: 6.05859,
            over_every_order: [39.20032, -4.89073, -6.41440, -1.06955, 1.08230],
        },
        Worked {
            of: of(PUT, 24_500.0),
            step: long,
            prices: [35.22541, 12.55840],
            parts: [-14.50368, -3.06768, -4.02512, -0.66635, -0.40419],
            gamma: 3.99234,
            over_every_order: [-14.50654, -3.06701, -4.02042, -0.66864, -0.40441],
        },
        Worked {
            of: of(PUT, 24_800.0),
            step: minute,
            prices: [161.17835, 152.87286],
            parts: [-7.40917, -0.16179, -0.32220, -0.10740, -0.30494],
            gamma: 0.09960,
            over_every_order: [-7.40917, -0.16179, -0.32219, -0.10740, -0.30495],
        },
        Worked {
            of: of(PUT, 24_690.0),
            step: average,
            prices: [18.20540, 10.77492],
            parts: [-6.17941, -1.25451, -0.09734, 0.0, 0.10078],
            gamma: 0.73793,
            over_every_order: [-6.17866, -1.25594, -0.09719, 0.0, 0.10130],
        },
        Worked {
            of: of(CALL, 24_690.0),
            step: average,
            prices: [5.67543, 8.08213],
            parts: [3.82251, -1.25451, -0.09734, 0.0, -0.06396],
            gamma: 0.73793,
            over_every_order: [3.82326, -1.25594, -0.09719, 0.0, -0.06343],
        },
        Worked {
            of: of(PUT, 24_690.0),
            step: into,
            prices: [23.36070, 10.62995],
            parts: [-7.27364, -5.45711, 0.0, 0.0, 0.0],
            gamma: 1.15066,
            over_every_order: [-7.27364, -5.45711, 0.0, 0.0, 0.0],
        },
    ]
}

#[test]
fn a_step_is_shared_out_as_worked_by_hand_and_the_parts_are_the_price() {
    for case in worked() {
        let [then, now] = &case.step;
        for (at, by_hand) in case.step.iter().zip(case.prices) {
            near(price(case.of, at), by_hand, 1e-5);
        }
        let found = shares(case.of, then, now).unwrap();
        for (found, by_hand) in parts(&found).into_iter().zip(case.parts) {
            near(found, by_hand, 2e-5);
        }
        let whole = price(case.of, now) - price(case.of, then);
        near(parts(&found).iter().sum(), whole, 1e-9);
    }
}

#[test]
fn gamma_is_what_the_index_did_beyond_delta_times_the_move() {
    for case in worked() {
        let [then, now] = &case.step;
        near(shares(case.of, then, now).unwrap().gamma, case.gamma, 2e-5);
    }
}

#[test]
fn no_part_hangs_on_the_order() {
    for case in worked() {
        let [then, now] = &case.step;
        let found = shares(case.of, then, now).unwrap();
        for (found, over_all) in parts(&found).into_iter().zip(case.over_every_order) {
            near(found, over_all, 0.10);
        }
    }
}

#[test]
fn an_index_that_stands_still_adds_nothing_and_time_alone_moves_no_expected_settlement() {
    let [then, now] = a_minute_of_the_average();
    let still = averaging(
        24_700.0,
        (0.044, 0.0097),
        (14.0 / 30.0, 24_650.0 + 50.0 / 16.0),
    );
    let still = Stand {
        moment: still,
        ..now
    };
    for side in [PUT, CALL] {
        let found = shares(of(side, 24_690.0), &then, &still).unwrap();
        near(found.index, 0.0, 1e-9);
        near(found.gamma, 0.0, 1e-9);
    }
    for [then, now] in [[then, now], into_the_average()] {
        for (index, gap) in [(false, false), (true, false), (false, true), (true, true)] {
            let settles = |time| {
                let at = point(&then, &now, [index, time, false, false, gap]);
                at.moment.settling.forward(at.forward)
            };
            near(settles(true), settles(false), 1e-9);
        }
    }
    let sure = of(CALL, 20_000.0);
    let moved = shares(sure, &then, &now).unwrap();
    near(moved.index, 0.5 * 20.0 * 1.0002, 0.01);
    let settled = shares(of(CALL, 12_000.0), &then, &now).unwrap();
    near(settled.index, 0.5 * 20.0 * 1.0002, 0.01);
    near(settled.gamma, 0.0, 1e-9);
}

#[test]
fn for_a_bought_option_gamma_never_falls_and_time_never_rises_but_for_interest() {
    for case in worked() {
        for strike in [24_300.0, 24_600.0, 24_700.0, 24_850.0, 25_200.0] {
            for side in [PUT, CALL] {
                let [then, now] = case.step.map(|at| Stand {
                    moment: Moment {
                        rate: 0.0,
                        ..at.moment
                    },
                    ..at
                });
                let found = shares(of(side, strike), &then, &now).unwrap();
                assert!(found.gamma >= -1e-9, "{side:?} {strike}: {found:?}");
                assert!(found.time <= 1e-9, "{side:?} {strike}: {found:?}");
            }
        }
    }
}

#[test]
fn minutes_summed_keep_the_way_there_and_back_that_one_step_from_the_start_forgets() {
    let put = of(PUT, 24_700.0);
    let at = |index: f64| stand(whole(index, 1.3, 1.25), 1.0, 0.0095, 0.0);
    let way = [24_700.0, 24_600.0, 24_500.0, 24_600.0, 24_700.0].map(at);
    let steps = way
        .windows(2)
        .map(|two| shares(put, &two[0], &two[1]).unwrap());
    let summed = steps.fold(Shares::default(), Shares::plus);
    let at_once = shares(put, &way[0], &way[4]).unwrap();
    near(summed.index, 0.0, 1e-9);
    assert_eq!((at_once.index, at_once.gamma), (0.0, 0.0));
    assert!(summed.gamma > 10.0, "{summed:?}");
}

#[test]
fn the_last_minute_settles_on_the_mean_and_no_volatility_gives_no_price() {
    let then = averaging(24_700.0, (0.002, 0.0007), (1.0 / 30.0, 24_691.0));
    let mean = (24_691.0 * 29.0 + 24_690.0) / 30.0;
    let now = averaging(24_690.0, (0.0, 0.0), (0.0, mean));
    let [then, now] = [then, now].map(|moment| stand(moment, 1.0, 0.0095, 0.0));
    let put = of(PUT, 24_695.0);
    let found = shares(put, &then, &now).unwrap();
    near(
        parts(&found).iter().sum::<f64>(),
        24_695.0 - mean - price(put, &then),
        1e-9,
    );
    assert!(found.gamma.is_finite() && found.index > 0.3, "{found:?}");
    let without = Stand {
        height: -0.0001,
        ..then
    };
    assert_eq!(shares(put, &then, &without), None);
    let [then, now] = a_minute();
    let steep = |height, beside, at: Stand| Stand {
        height,
        beside,
        ..at
    };
    let (then, now) = (steep(0.012, -0.010, then), steep(0.008, 0.001, now));
    assert_eq!(shares(put, &then, &now), None);
}
