use super::*;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::nights::{evening, morning};
use crate::whatif::spot::Minutes;
use std::cell::RefCell;
use std::sync::OnceLock;
use time::macros::date;

pub(crate) fn market(morning: f64) -> Held {
    let still = Market::of(Truth::Moves, weekdays(date!(2023 - 03 - 01), 20));
    Held::of(Market {
        morning,
        uneven: 0.8,
        noise: 0.0005,
        height: 0.02,
        strikes_a_side: 40,
        untraded_in: 1_000_000,
        list_moves: 0,
        ..still
    })
}

pub(crate) fn judged(held: &Held, at: usize) -> Judged {
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

fn by_the_clock(day: &Judged) -> DecayOfDay {
    decay_of(day, |_, _| None)
}

fn of_days(held: &Held, days: impl Iterator<Item = DecayOfDay>) -> Vec<DecayOfDay> {
    let mut days: Vec<DecayOfDay> = days.collect();
    let read = 0..days.len();
    let read: Vec<Judged> = read.map(|at| judged(held, at)).collect();
    let evenings: Vec<Evening> = read.iter().filter_map(evening).collect();
    let mornings: Vec<Morning> = read.iter().filter_map(morning).collect();
    add_the_nights(&mut days, &evenings, &mornings, &held.trading);
    days
}

pub(crate) fn drifting_market(drift: f64) -> Vec<DecayOfDay> {
    let mut held = market(1.0);
    held.market.drift = drift;
    let alone = Alone { time: 0.0, drift };
    let days = 0..held.market.days().len();
    let days = days.map(|at| decay_of(&judged(&held, at), |_, _| Some(alone)));
    of_days(&held, days)
}

pub(crate) fn decays(held: &Held) -> Vec<DecayOfDay> {
    let days = 0..held.market.days().len();
    of_days(held, days.map(|at| by_the_clock(&judged(held, at))))
}

pub(crate) fn true_market() -> &'static [DecayOfDay] {
    static DAYS: OnceLock<Vec<DecayOfDay>> = OnceLock::new();
    DAYS.get_or_init(|| decays(&market(1.0)))
}

pub(crate) fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-6, "{found} for {expected}");
}

#[test]
fn an_option_is_found_at_the_end_by_its_strike_in_a_list_that_has_moved() {
    let held = market(1.0);
    let day = held.market.days()[1];
    let mut frames = held.market.frames(&day);
    let moves_at = unix_second(day.date, time!(11:00)) * 1000;
    for frame in frames
        .iter_mut()
        .filter(|frame| frame.timestamp_ms > moves_at)
    {
        frame.strikes.remove(0);
        frame.calls.remove(0);
        frame.puts.remove(0);
    }
    let moved = Judged::read(day, &frames, &held.known()).unwrap();
    let (moved, whole) = (by_the_clock(&moved), &true_market()[1]);
    assert_eq!(moved.missed, whole.missed);
    for (cell, sums) in &moved.parts {
        assert_eq!(*sums, whole.parts[cell], "{cell:?}");
    }
    assert_eq!(moved.parts.len(), whole.parts.len());
}

#[test]
fn an_hour_with_a_jump_in_it_is_not_still_and_none_runs_past_the_last_minute() {
    let held = market(1.0);
    for (at, latest) in [(0, Some(time!(14:20))), (1, None)] {
        let mut day = judged(&held, at);
        let at = |time| unix_second(day.day.date, time);
        let jumps = [at(time!(9:47)), at(time!(14:19))];
        let minutes = day.minutes.within(0, u64::MAX).map(|(second, price)| {
            let off = if jumps.contains(&second) { 1.002 } else { 1.0 };
            (second, price * off)
        });
        let minutes = Minutes::of_closes(minutes);
        let (morning, latest) = (at(time!(9:50)), latest.map(at));
        day.minutes = minutes;
        let hour = |part: Part| still_hour(&day, part.of(&day).unwrap());
        assert_eq!(hour(Part::Morning), Some(morning));
        assert_eq!(hour(Part::Afternoon), latest);
    }
}

#[test]
fn an_hour_with_a_minute_missing_is_not_called_still() {
    let held = market(1.0);
    let mut day = judged(&held, 0);
    let at = |time| unix_second(day.day.date, time);
    let (first, after_the_gap) = (at(time!(9:30)), at(time!(9:50)));
    let gone = at(time!(9:47));
    let morning = |day: &Judged| still_hour(day, Part::Morning.of(day).unwrap());
    let whole: Vec<(u64, f64)> = day.minutes.within(0, u64::MAX).collect();
    let of = |held: &[(u64, f64)]| Minutes::of_closes(held.iter().copied());
    assert_eq!(morning(&day), Some(first));
    let without: Vec<(u64, f64)> = whole.into_iter().filter(|(at, _)| *at != gone).collect();
    day.minutes = of(&without);
    assert_eq!(morning(&day), Some(after_the_gap));
}

#[test]
fn a_frame_the_reader_refused_is_counted_with_the_day() {
    let mut day = judged(&market(1.0), 0);
    day.unread = Missed::from([("frame_short_payload".to_string(), 2)]);
    assert_eq!(by_the_clock(&day).missed["frame_short_payload"], 2);
}

#[test]
fn the_first_still_hour_of_each_part_is_kept_apart_from_the_proof() {
    let held = market(1.0);
    let day = judged(&held, 0);
    let at = |time| unix_second(day.day.date, time);
    let hour = |part: Part| still_hour(&day, part.of(&day).unwrap());
    assert_eq!(hour(Part::Morning), Some(at(time!(9:30))));
    assert_eq!(hour(Part::Midday), Some(at(time!(11:55))));
    assert_eq!(hour(Part::Afternoon), Some(at(time!(13:25))));
    assert_eq!(hour(Part::Last), None);
    let found = by_the_clock(&day);
    let parts: Vec<Part> = found.still_hours.keys().map(|(part, _)| *part).collect();
    assert_eq!(parts.len(), 6);
    let morning = found.still_hours[&(Part::Morning, Strikes::AtTheMoney)];
    let (then, now) = (at(time!(9:30)), at(time!(10:30)));
    let price = |second| {
        let prices = day.prices(second).unwrap();
        let near = |strike: &f64| (*strike - day.cut(then).unwrap().forward).abs() <= 25.0;
        let at = prices.strikes.iter().position(near).unwrap();
        prices.calls[at].unwrap() + prices.puts[at].unwrap()
    };
    near(morning.traded.lost, price(then) - price(now));
}

#[test]
fn each_kind_of_day_has_its_own_parts_and_only_the_settlement_s_own_proves_no_clock() {
    let held = market(1.0);
    let ends = [(0, Part::Day, time!(15:30)), (1, Part::Last, time!(15:15))];
    for (at, part, time) in ends {
        let day = judged(&held, at);
        let last = unix_second(day.day.date, time);
        assert_eq!(part.of(&day).unwrap().1, last);
        let before: Vec<(u64, f64)> = day.minutes.within(0, last - 1).collect();
        let mut cut_short = judged(&held, at);
        cut_short.minutes = Minutes::of_closes(before);
        let found = by_the_clock(&cut_short);
        assert_eq!(found.missed.get("end_no_index"), Some(&1));
        assert!(!found.parts.contains_key(&(part, Strikes::AtTheMoney)));
    }
    let of = |at: usize| -> Vec<Part> {
        let keys = true_market()[at].parts.keys();
        let near = keys.filter(|(_, strikes)| *strikes == Strikes::AtTheMoney);
        near.map(|(part, _)| *part).collect()
    };
    assert_eq!(of(0), [Part::Day, Part::Night]);
    assert_eq!(of(1), Part::judged(0));
    assert!(Part::judged(2).is_empty());
    for days_left in NEAR {
        for part in Part::judged(days_left) {
            let clock = part.proves() == "the_clock";
            assert_eq!(clock, *part != Part::Last);
            let after = part.after();
            assert_eq!(after.is_none(), *part == Part::Night);
            assert!(after.is_none_or(|after| Part::JUDGED_AFTER.contains(&after)));
        }
    }
}

#[test]
fn a_night_goes_from_the_close_to_the_next_day_s_first_minutes_and_is_missed_by_name() {
    let held = market(1.0);
    let (eve, day) = (judged(&held, 0), judged(&held, 1));
    let sums = true_market()[0].parts[&(Part::Night, Strikes::AtTheMoney)];
    let close = eve.cut(eve.hours.close).unwrap();
    let opens = day.cut(day.hours.open + 300).unwrap();
    near(sums.movement, (opens.forward / close.forward).ln());
    assert!(sums.clock[0] > 0.0 && sums.errors[0].abs() < 0.02 * sums.clock[0]);
    let one = || vec![by_the_clock(&eve)];
    let evenings: Vec<Evening> = evening(&eve).into_iter().collect();
    let mornings: Vec<Morning> = morning(&day).into_iter().collect();
    for (evenings, mornings) in [(&evenings[..], &[][..]), (&[][..], &mornings[..])] {
        let mut days = one();
        add_the_nights(&mut days, evenings, mornings, &held.trading);
        assert_eq!(days[0].missed.get("no_night"), Some(&1));
        assert_eq!(days[0].parts, one()[0].parts);
    }
}

#[test]
fn a_pair_at_the_money_that_did_not_trade_leaves_the_part_out_by_name() {
    let mut held = market(1.0);
    held.market.untraded_in = 1;
    let found = by_the_clock(&judged(&held, 1));
    assert!(found.parts.is_empty());
    assert_eq!(found.missed.get("start_no_forward"), Some(&4));
    held.market.untraded_in = 2;
    let days = held.market.days().len();
    let missed = (0..days).filter_map(|at| {
        let day = by_the_clock(&judged(&held, at));
        let parts = Part::judged(day.days_left).iter();
        let missed = parts.filter(|part| {
            **part != Part::Night && !day.parts.contains_key(&(**part, Strikes::AtTheMoney))
        });
        let named = day.missed.iter();
        let named = named.filter(|(why, _)| *why != "nothing_further_out");
        assert_eq!(
            named.map(|(_, count)| count).sum::<u64>(),
            missed.count() as u64
        );
        day.missed.get("no_pair_at_the_money").copied()
    });
    assert!(missed.count() > 3);
}

#[test]
fn the_second_try_takes_what_time_does_in_the_rule_and_changes_nothing_in_the_first() {
    let held = market(1.0);
    let own = [
        vec![(After::Close, Group::OneLeft)],
        vec![
            (After::Long, Group::ExpiryDay),
            (After::Long, Group::ExpiryDay),
            (After::Sixty, Group::ExpiryDay),
            (After::Fifteen, Group::LastHour),
        ],
    ];
    for (at, own) in own.into_iter().enumerate() {
        let day = judged(&held, at);
        let asked = RefCell::new(Vec::new());
        let of = |alone: &dyn Fn(Group) -> Option<Alone>| {
            asked.borrow_mut().clear();
            decay_of(&day, |after, group| {
                asked.borrow_mut().push((after, group));
                alone(group)
            })
        };
        let without = of(&|_| None);
        assert_eq!(*asked.borrow(), own);
        assert!(without.with_drift.is_empty());
        assert_eq!(without, by_the_clock(&day));
        let part = Part::judged(day.day.days_left)[0];
        let place = (part, Strikes::FurtherOut);
        for (rule, time) in [(0, 0.0), (1, 1.0)] {
            let same = of(&|_| Some(Alone { time, drift: 0.0 }));
            assert_eq!(same.with_drift.len(), same.parts.len());
            let (second, first) = (same.with_drift[&place], same.parts[&place]);
            assert_eq!(second.options, first.options);
            near(second.errors[rule], first.errors[rule]);
            near(second.time[rule], first.time[rule]);
            let close = (part, Strikes::AtTheMoney);
            let (straddle, by_rule) = (same.with_drift[&close], same.parts[&close]);
            assert_eq!(straddle.traded.options, 2);
            near(straddle.traded.errors[rule], by_rule.traded.errors[rule]);
            assert_eq!(second.time[0], second.time[1], "one time for both");
            assert!((second.time[1 - rule] - first.time[1 - rule]).abs() > 1e-3);
        }
        let rising = of(&|group| {
            let late = group == Group::LastHour;
            (!late).then_some(Alone {
                time: 0.0,
                drift: 0.4,
            })
        });
        assert_eq!(
            (&rising.parts, &rising.missed),
            (&without.parts, &without.missed)
        );
        let (with, by_clock) = (rising.with_drift[&place], rising.parts[&place]);
        assert!(with.time[0] < 0.9 * by_clock.time[0]);
        near(with.lean, by_clock.lean);
        assert_eq!(with.clock, by_clock.time);
        let late = (Part::Last, Strikes::AtTheMoney);
        assert!(!rising.with_drift.contains_key(&late));
    }
}
