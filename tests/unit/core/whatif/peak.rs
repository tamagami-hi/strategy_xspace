use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::support::Cell as Quote;
use crate::whatif::behind::tests::{REMEMBERS, RULE, TILT, VIX};
use crate::whatif::handed::{BEGAN, BOTTOM, CALL, Handed, LATER, PUT, fall, heat, known};
use crate::whatif::played::tests::{Frames, seconds_day};
use crate::whatif::rules::{Alone, Dials};

fn on_the_tick(price: f64) -> i64 {
    (price * 20.0).round() as i64 * 5
}

fn index_of(peaks: &Peaks<'_>) -> f64 {
    peaks.known.moment().index
}

fn by_the_rule(peaks: &Peaks<'_>, of: Contract, (way, highest): (Way, Reached), index: f64) -> f64 {
    let since = (peaks.known.second() - highest.second) / MINUTE;
    let since = (since as f64).clamp(1.0, 120.0);
    let to = Moment {
        index,
        ..peaks.known.moment()
    };
    let cut = peaks.known.cut().level_beyond();
    let usual_days = (index / index_of(peaks)).ln().abs() / cut.height;
    let group = peaks.behind.group(usize::from(peaks.known.minute()) - 555);
    let rule = rule_after(since, &RULE, (group, way), (VIX, usual_days)).unwrap();
    predict(&cut, rule, to, of.side, of.strike).unwrap()
}

#[test]
fn the_peak_is_the_highest_price_since_the_move_began_and_not_since_the_open() {
    let day = Handed::fell(1)
        .with(10, PUT, 512.35)
        .with(BEGAN - 1, PUT, 470.0)
        .with(88, PUT, 451.25)
        .with(100, PUT, 451.25);
    let found = day.peak(LATER, &[PUT]).unwrap();
    assert_eq!((found.way, found.both_sides), (Way::Fall, false));
    assert_eq!(found.since, day.second(BEGAN));
    let reached = |paise, minute| Reached {
        paise,
        second: day.second(minute),
    };
    assert_eq!(found.highest, reached(45_125, 88));
    assert_eq!(found.index_then_paise, Some(2_472_000));
    assert_eq!(found.days_highest, reached(51_235, 10));
}

#[test]
fn without_a_fast_move_its_way_there_is_no_peak() {
    let straddle = [CALL, PUT];
    let calm = Handed::of(1, |minute| 25_000.0 + (minute % 7) as f64 * 5.0, heat);
    let (fell, rose) = (Handed::fell(1), Handed::rose());
    let none = Err(NoPeak::NoFastMove);
    for legs in [&[PUT][..], &[CALL], &straddle] {
        assert_eq!(calm.peak(LATER, legs), none);
    }
    assert_eq!(fell.peak(LATER, &[CALL]), none);
    assert_eq!(rose.peak(LATER, &[PUT]), none);
    assert_eq!(fell.peak(BEGAN + 18, &[PUT]), none);
    assert!(fell.peak(BEGAN + 19, &[PUT]).is_ok());
    for (day, way) in [(&fell, Way::Fall), (&rose, Way::Rise)] {
        let found = day.peak(LATER, &straddle).unwrap();
        assert_eq!((found.way, found.both_sides), (way, true));
    }
    assert_eq!(NoPeak::NoFastMove.name(), "no_fast_move");
}

#[test]
fn a_second_fast_move_starts_a_new_peak() {
    let day = Handed::fell(1).with(88, PUT, 900.0).with(224, PUT, 700.0);
    let of = |minute| {
        let found = day.peak(minute, &[PUT]).unwrap();
        (found.since, found.highest.paise, found.days_highest.paise)
    };
    assert_eq!(of(210), (day.second(BEGAN), 90_000, 90_000));
    assert_eq!(of(230), (day.second(200), 70_000, 90_000));
}

#[test]
fn a_contract_that_has_not_traded_since_the_move_began_has_no_peak() {
    let whole = Handed::fell(1);
    let silent = (BEGAN..=LATER).fold(whole, |day, minute| day.with(minute, PUT, None));
    assert_eq!(silent.peak(LATER, &[PUT]), Err(NoPeak::NotTraded));
    let name = NoPeak::NotTraded.name();
    assert_eq!(name, "not_traded_since_the_move_began");
    let once = silent.with(95, PUT, 300.0);
    let straddle = once.peak(LATER, &[CALL, PUT]).unwrap();
    assert_eq!(straddle.highest.second, once.second(95));
}

#[test]
fn the_level_found_priced_again_gives_back_the_peak() {
    for (day, of, way) in [
        (Handed::fell(1), PUT, Way::Fall),
        (Handed::rose(), CALL, Way::Rise),
        (Handed::fell(0), PUT, Way::Fall),
    ] {
        day.at(LATER, |peaks| {
            let found = peaks.of(&[of]).unwrap();
            let again = found.again.unwrap();
            let level = again.level_paise as f64 / 100.0;
            let price = by_the_rule(peaks, of, (way, found.highest), level);
            let off = price - found.highest.paise as f64 / 100.0;
            assert!(off.abs() < 0.02, "{off} at {level}");
            assert_eq!(
                again.level_paise - again.still_paise,
                paise(index_of(peaks))
            );
            let then = found.index_then_paise.unwrap() as f64 / 100.0;
            assert!(way.gone(then, level) > 0.0, "{level} after {then}");
        });
    }
}

#[test]
fn a_put_after_a_fall_needs_less_than_volatility_held_and_a_call_after_a_rise_more() {
    for (day, of, way, less) in [
        (Handed::fell(1), PUT, Way::Fall, true),
        (Handed::rose(), CALL, Way::Rise, false),
    ] {
        day.at(LATER, |peaks| {
            let found = peaks.of(&[of]).unwrap();
            let answers = Rule::Slope(Dials {
                alone: Alone::NOTHING,
                answer: 2.0,
            });
            let [by_rule, held] = [answers, Rule::Keeps].map(|rule| {
                let again = peaks.again(&[of], (way, found.highest), |_| Some(rule));
                again.unwrap().still_paise.abs()
            });
            assert_eq!(by_rule < held, less, "{by_rule} {held}");
            assert!((by_rule - held).abs() > 50, "{by_rule} {held}");
        });
    }
}

#[test]
fn the_whole_three_percent_is_searched_and_nothing_beyond_them() {
    let day = Handed::fell(1);
    let worth = |share: f64| {
        day.at(LATER, |peaks| {
            let index = index_of(peaks) * (1.0 - share);
            let since = Reached {
                paise: 0,
                second: day.second(BOTTOM),
            };
            by_the_rule(peaks, PUT, (Way::Fall, since), index)
        })
    };
    let peaked = |price: f64| {
        let day = Handed::fell(1).with(BOTTOM, PUT, price);
        day.peak(LATER, &[PUT]).unwrap()
    };
    let found = peaked(worth(0.0298)).again.unwrap();
    let share = -found.still_paise as f64 / 2_485_000.0;
    assert!((share - 0.0298).abs() < 1e-5, "{share}");
    let too_far = peaked(worth(0.0302));
    assert_eq!(too_far.again, Err(Untold::OutOfReach));
    assert_eq!(Untold::OutOfReach.name(), "out_of_reach");
    assert!(too_far.went.is_ok());
}

#[test]
fn the_three_parts_lead_from_the_peak_to_the_price_now_to_the_paisa() {
    let further = Contract {
        strike: 24_600.0,
        ..PUT
    };
    for day in [Handed::fell(1), Handed::fell(0)] {
        for minute in [91, 104, LATER, 171, 199] {
            for legs in [&[PUT][..], &[further], &[CALL, PUT]] {
                let found = day.peak(minute, legs).unwrap();
                let now = day.at(minute, |peaks| {
                    let prices = peaks.known.prices();
                    let price = |leg: &Contract| prices.price(leg.side, leg.strike);
                    legs.iter().map(|leg| price(leg).unwrap()).sum::<f64>()
                });
                let went = found.went.unwrap();
                let parts = went.index_paise + went.time_paise + went.cooled_paise;
                let gone = match found.highest.second == day.second(minute) {
                    true => 0,
                    false => on_the_tick(now) - found.highest.paise,
                };
                assert_eq!(parts, gone, "{minute}: {went:?}");
            }
        }
    }
}

#[test]
fn each_part_is_its_own_force() {
    let at_the_money = Contract {
        strike: 24_700.0,
        ..PUT
    };
    let stays = |minute: usize| fall(minute.min(BOTTOM));
    let warm = |minute: usize| heat(minute.min(BOTTOM));
    let went = |day: Handed, of| day.peak(LATER, &[of]).unwrap().went.unwrap();
    let time_alone = went(Handed::of(1, stays, warm), at_the_money);
    assert_eq!(time_alone.index_paise, 0);
    assert!(time_alone.cooled_paise.abs() <= 3, "{time_alone:?}");
    assert!(time_alone.time_paise < -200, "{time_alone:?}");
    let cools = went(Handed::of(1, stays, heat), at_the_money);
    assert_eq!(cools.index_paise, 0);
    assert!(cools.cooled_paise < -500, "{cools:?}");
    let comes_back = went(Handed::of(1, fall, warm), PUT);
    assert!(comes_back.index_paise < -8_000, "{comes_back:?}");
}

#[test]
fn one_minute_is_the_one_step_between_its_two_smiles() {
    let day = Handed::fell(1).with(BOTTOM, PUT, 420.0);
    let went = day.peak(BOTTOM + 1, &[PUT]).unwrap().went.unwrap();
    let timed = day.world.timed(day.today.day);
    let stood = |minute: usize| {
        let (index, height) = (fall(minute), heat(minute));
        let second = day.second(minute);
        let moment = Moment {
            tau: timed.clock.left(second),
            years: timed.years(second),
            rate: day.at(minute, |peaks| peaks.known.moment().rate),
            index,
            settling: Settling::Whole,
        };
        let x = (PUT.strike / index).ln() / moment.tau.sqrt();
        Stand {
            moment,
            gap: 1.0,
            height,
            beside: TILT * x + 0.9 * x * x,
        }
    };
    let step = shares(PUT, &stood(BOTTOM), &stood(BOTTOM + 1)).unwrap();
    let off = [
        went.index_paise - paise(step.index),
        went.time_paise - paise(step.time),
    ];
    assert!(off.iter().all(|off| off.abs() <= 1), "{went:?} {step:?}");
}

#[test]
fn a_minute_without_a_chain_is_one_longer_step_and_the_peak_s_own_is_needed() {
    let whole = Handed::fell(1).peak(LATER, &[PUT]).unwrap();
    let mut gaps = Handed::fell(1);
    gaps.silent = [95, 96].into_iter().chain(105..=112).collect();
    let found = gaps.peak(LATER, &[PUT]).unwrap();
    assert_eq!((found.highest, found.again), (whole.highest, whole.again));
    let (all, some) = (whole.went.unwrap(), found.went.unwrap());
    let sum = |went: Went| went.index_paise + went.time_paise + went.cooled_paise;
    assert_eq!(sum(all), sum(some));
    assert!(
        (all.index_paise - some.index_paise).abs() < 100,
        "{all:?} {some:?}"
    );
    let strikes = (0..25).map(|at| 24_400.0 + 50.0 * f64::from(at));
    let alone = strikes.fold(Handed::fell(1), |day, strike| {
        let of = |side| Contract { side, strike };
        let day = day.with(BOTTOM, of(Side::Call), None);
        match strike == PUT.strike {
            true => day,
            false => day.with(BOTTOM, of(Side::Put), None),
        }
    });
    let alone = alone.peak(LATER, &[PUT]).unwrap();
    assert_eq!(alone.highest, whole.highest);
    assert_eq!(alone.went, Err(Untold::NoSmile));
}

#[test]
fn inside_the_settlement_s_average_the_parts_are_not_told_and_the_level_is() {
    let late = |minute: usize| match minute {
        ..=300 => 25_000.0,
        301..=330 => 25_000.0 - 10.0 * (minute - 300) as f64,
        _ => 24_700.0 + 3.0 * (minute - 330) as f64,
    };
    let of = |days_left, minute| {
        let day = Handed::of(days_left, late, |_| 0.0085);
        day.peak(minute, &[PUT]).unwrap()
    };
    assert!(of(0, 345).went.is_ok());
    let found = of(0, 350);
    assert_eq!(found.went, Err(Untold::PartOfTheSettlementIsKnown));
    let name = Untold::PartOfTheSettlementIsKnown.name();
    assert_eq!(name, "part_of_the_settlement_is_known");
    assert!(found.again.unwrap().still_paise < 0);
    assert!(of(1, 350).went.is_ok());
}

#[test]
fn at_the_peak_s_own_minute_nothing_is_missing() {
    let day = Handed::fell(1).with(BOTTOM, PUT, 500.0);
    let found = day.peak(BOTTOM, &[PUT]).unwrap();
    assert_eq!(found.highest.second, day.second(BOTTOM));
    let again = Again {
        level_paise: 2_470_000,
        still_paise: 0,
    };
    assert_eq!(found.again, Ok(again));
    assert_eq!(found.went, Ok(Went::default()));
}

#[test]
fn later_minutes_of_nonsense_change_nothing_and_none_is_asked_for() {
    for (days_left, minute) in [(1, 85), (1, LATER), (0, 215)] {
        let day = Handed::fell(days_left);
        let mut other = Handed::fell(days_left);
        for at in minute + 1..=375 {
            other.today.logs[at] = (20_000.0 + (at % 11) as f64 * 900.0).ln();
            other.today.heights[at] = 0.03;
        }
        let other = other.with(minute + 1, PUT, 9_999.0).with(300, PUT, 8_888.0);
        for legs in [&[PUT][..], &[CALL, PUT]] {
            let (found, same) = (day.peak(minute, legs), other.peak(minute, legs));
            assert_eq!(found, same);
            let told = |found: Result<Peak, NoPeak>| found.unwrap().untested().to_string();
            assert_eq!(told(found).into_bytes(), told(same).into_bytes());
        }
        let latest = day.played(minute, |played, known, behind| {
            let peaks = Peaks::read(played, known, behind, &RULE);
            assert!(peaks.of(&[PUT]).is_ok());
            played.latest.get()
        });
        assert_eq!(latest, day.second(minute));
    }
}

fn by_seconds(day: &Handed, inside: i64, at_the_end: i64) -> Frames {
    let whole = |rupees: f64| (rupees * 100.0).round() as i64;
    day.played(LATER, |played, known, _| {
        let open = known.hours().open;
        let mut frames = Frames::new();
        for minute in 1..=LATER as i64 {
            let ends = open + minute as u64 * MINUTE;
            let prices = played.traded(open, ends).unwrap();
            let index = whole(played.closes(ends).index.unwrap());
            for (second, volume, more) in [
                (ends - MINUTE, 20 * minute - 10, inside),
                (ends - 30, 20 * minute - 5, inside),
                (ends - 1, 20 * minute, at_the_end),
            ] {
                let sides = prices.calls.iter().zip(&prices.puts);
                let rows = prices.strikes.iter().zip(sides);
                let rows = rows.map(|(strike, (call, put))| {
                    let quote = |price: &Option<f64>, more: i64| Quote {
                        ltp: whole(price.unwrap()) + more,
                        volume,
                        ..Quote::default()
                    };
                    (whole(*strike), quote(call, 0), quote(put, more))
                });
                frames.push((second, (index, 1_400), rows.collect()));
            }
        }
        frames
    })
}

#[test]
fn a_price_inside_a_minute_above_the_peak_changes_nothing() {
    let day = Handed::fell(1);
    let of = day.today.day;
    let read = |inside, at_the_end| {
        let frames = by_seconds(&day, inside, at_the_end);
        let (_root, seconds) = seconds_day(of.date, of.expiry, &frames);
        let known = known(&seconds, (&day.world, of), LATER);
        let behind = day.world.behind(of, REMEMBERS);
        let peaks = Peaks::read(&seconds, &known, &behind, &RULE);
        peaks.of(&[PUT]).unwrap()
    };
    let calm = read(0, 0);
    let minutes = day.peak(LATER, &[PUT]).unwrap();
    assert_eq!((calm.since, calm.highest), (minutes.since, minutes.highest));
    assert_eq!(read(5_000, 0), calm);
    assert_eq!(read(0, 5_000).highest.paise, calm.highest.paise + 5_000);
}

#[test]
fn a_straddle_is_both_prices_together_and_looks_the_way_of_the_last_move() {
    let straddle = [CALL, PUT];
    let day = Handed::fell(1).with(92, PUT, 640.0).with(92, CALL, 20.5);
    let found = day.peak(LATER, &straddle).unwrap();
    assert_eq!(
        (found.highest.paise, found.highest.second),
        (66_050, day.second(92))
    );
    assert!(found.again.unwrap().still_paise < 0);
    let turned = |minute: usize| match minute {
        ..=200 => fall(minute),
        201..=230 => 24_850.0 + 10.0 * (minute - 200) as f64,
        _ => 25_150.0,
    };
    let found = Handed::of(1, turned, heat).peak(240, &straddle).unwrap();
    assert_eq!((found.way, found.both_sides), (Way::Rise, true));
    assert_eq!(found.since, day.second(200));
}
