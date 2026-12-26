use super::*;
use crate::whatif::cut::Prices;
use crate::whatif::cut::tests::value;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::spot::Minutes;
use std::sync::OnceLock;
use time::macros::date;

pub(crate) fn market(morning: f64) -> Held {
    let still = Market::of(Truth::Moves, weekdays(date!(2023 - 03 - 01), 12));
    Held::of(Market {
        morning,
        untraded_in: 1_000_000,
        list_moves: 0,
        ..still
    })
}

fn judged(held: &Held, at: usize) -> Judged {
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

pub(crate) fn decays(held: &Held) -> Vec<DecayOfDay> {
    let days = 0..held.market.days().len();
    days.map(|at| decay_of(&judged(held, at))).collect()
}

pub(crate) fn true_market() -> &'static [DecayOfDay] {
    static DAYS: OnceLock<Vec<DecayOfDay>> = OnceLock::new();
    DAYS.get_or_init(|| decays(&market(1.0)))
}

pub(crate) fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-6, "{found} for {expected}");
}

#[test]
fn a_part_sums_the_real_price_less_the_predicted_and_what_time_alone_took() {
    let held = market(1.0);
    let day = judged(&held, 0);
    let at = |time| unix_second(day.day.date, time);
    let (from, to) = (at(time!(9:30)), at(time!(11:20)));
    let (start, end) = (day.cut(from).unwrap(), day.cut(to).unwrap());
    let sums = decay_of(&day).parts[&(Part::Morning, Strikes::AtTheMoney)];
    let (then, now) = (day.prices(from).unwrap(), day.prices(to).unwrap());
    let nearest = |strike: &&f64| (*strike - start.forward).abs() <= 25.0;
    let strike = *then.strikes.iter().find(nearest).unwrap();
    let place = then
        .strikes
        .iter()
        .position(|held| *held == strike)
        .unwrap();
    let price = |prices: &Prices| prices.calls[place].unwrap() + prices.puts[place].unwrap();
    near(sums.lost, price(then) - price(now));
    let straddle = |forward: f64, moment, sigma| {
        SIDES
            .map(|side| value(side, forward, strike, moment, sigma))
            .iter()
            .sum::<f64>()
    };
    let x = |forward: f64, tau: f64| (strike / forward).ln() / tau.sqrt();
    let kept = start.at(x(start.forward, start.moment.tau)).unwrap();
    let moved = start.at(x(end.forward, end.moment.tau)).unwrap();
    near(
        sums.as_traded[0],
        price(now) - straddle(end.forward, end.moment, moved),
    );
    near(
        sums.as_traded[1],
        price(now) - straddle(end.forward, end.moment, kept),
    );
    near(sums.movement, (end.forward / start.forward).ln());
    let first = straddle(start.forward, start.moment, kept);
    let stood = start.at(x(start.forward, end.moment.tau)).unwrap();
    near(
        sums.time[0],
        first - straddle(start.forward, end.moment, stood),
    );
    near(
        sums.time[1],
        first - straddle(start.forward, end.moment, kept),
    );
    let back = |sigma| straddle(start.forward, end.moment, sigma);
    let there = end.at(x(start.forward, end.moment.tau)).unwrap();
    let its_own = end.at(x(end.forward, end.moment.tau)).unwrap();
    near(sums.errors[0], back(there) - back(stood));
    near(sums.errors[1], back(its_own) - back(kept));
    near(sums.time_value, first - (start.forward - strike).abs());
}

#[test]
fn further_out_are_the_options_one_to_two_heights_away_on_their_own_side() {
    let mut held = market(1.0);
    held.market.untraded_in = 3;
    let day = judged(&held, 1);
    let from = unix_second(day.day.date, time!(11:20));
    let start = day.cut(from).unwrap();
    let (then, now) = (
        day.prices(from).unwrap(),
        day.prices(unix_second(day.day.date, time!(13:25))).unwrap(),
    );
    let to = unix_second(day.day.date, time!(13:25));
    let (end, standing) = (day.cut(to).unwrap(), day.timed().standing(&start, to));
    let (mut wanted, mut lost) = (0, 0.0);
    for (at, strike) in then.strikes.iter().enumerate() {
        let heights = (strike / start.forward).ln() / start.moment.tau.sqrt() / start.height;
        let side = if heights < 0.0 { Side::Put } else { Side::Call };
        let traded = then.of(side)[at].is_some() && now.of(side)[at].is_some();
        let there = standing.place(*strike, start.forward).unwrap();
        let reached = [&start, &end].iter().all(|cut| cut.at(there).is_some());
        if (1.0..=2.0).contains(&heights.abs()) && traded && reached {
            wanted += 1;
            lost += then.of(side)[at].unwrap() - now.of(side)[at].unwrap();
        }
    }
    let found = decay_of(&day).parts[&(Part::Midday, Strikes::FurtherOut)];
    assert!(wanted > 1);
    assert_eq!(found.options, wanted);
    near(found.lost, lost);
    near(found.movement, (end.forward / start.forward).ln());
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
    let (moved, whole) = (decay_of(&moved), &true_market()[1]);
    assert_eq!(moved.missed, whole.missed);
    for (cell, sums) in &moved.parts {
        assert_eq!(*sums, whole.parts[cell], "{cell:?}");
    }
    assert_eq!(moved.parts.len(), whole.parts.len());
}

#[test]
fn the_forward_at_the_end_is_the_options_own_not_the_index_s() {
    let held = market(1.0);
    let day = judged(&held, 0);
    let end = unix_second(day.day.date, time!(11:20));
    let shifted = day.minutes.within(0, u64::MAX).map(|(second, price)| {
        let off = if second == end { 27.0 } else { 0.0 };
        (second, price + off)
    });
    let mut away = judged(&held, 0);
    away.minutes = Minutes::of_closes(shifted);
    let of = |day: &Judged| decay_of(day).parts[&(Part::Morning, Strikes::AtTheMoney)];
    for rule in 0..RULES.len() {
        near(of(&away).errors[rule], of(&day).errors[rule]);
        near(of(&away).as_traded[rule], of(&day).as_traded[rule]);
    }
}

#[test]
fn an_expiry_day_s_last_part_ends_a_quarter_of_an_hour_before_the_settlement() {
    let held = market(1.0);
    for (at, time) in [(0, time!(15:30)), (1, time!(15:15))] {
        let day = judged(&held, at);
        let last = unix_second(day.day.date, time);
        assert_eq!(Part::Last.of(&day).unwrap().1, last);
        let before: Vec<(u64, f64)> = day.minutes.within(0, last - 1).collect();
        let mut cut_short = judged(&held, at);
        cut_short.minutes = Minutes::of_closes(before);
        let found = decay_of(&cut_short);
        assert_eq!(found.missed.get("end_no_index"), Some(&1));
        assert!(!found.parts.contains_key(&(Part::Last, Strikes::AtTheMoney)));
    }
}

#[test]
fn a_pair_at_the_money_that_did_not_trade_leaves_the_part_out_by_name() {
    let mut held = market(1.0);
    held.market.untraded_in = 1;
    let found = decay_of(&judged(&held, 0));
    assert!(found.parts.is_empty());
    assert_eq!(found.missed.get("start_no_forward"), Some(&4));
    held.market.untraded_in = 3;
    let days = held.market.days().len();
    let missed = (0..days).filter_map(|at| {
        let day = decay_of(&judged(&held, at));
        let held = Part::ALL.map(|part| day.parts.contains_key(&(part, Strikes::AtTheMoney)));
        let missed = held.iter().filter(|held| !**held).count() as u64;
        let named = day.missed.iter();
        let named = named.filter(|(why, _)| *why != "nothing_further_out");
        assert_eq!(named.map(|(_, count)| count).sum::<u64>(), missed);
        day.missed.get("no_pair_at_the_money").copied()
    });
    assert!(missed.count() > 3);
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
    assert_eq!(decay_of(&day).missed["frame_short_payload"], 2);
}

#[test]
fn the_lean_is_what_the_reading_alone_adds_to_a_smooth_smile_that_stands_still() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let second = |time| unix_second(day.day.date, time);
    let (from, to) = (second(time!(15:00)), second(time!(15:15)));
    let (start, end) = (day.cut(from).unwrap(), day.cut(to).unwrap());
    let standing = day.timed().standing(&start, to);
    let sums = decay_of(&day).parts[&(Part::Last, Strikes::AtTheMoney)];
    let bend = start.curve.unwrap() / start.height.powi(2);
    let smile = |x: f64| start.height + start.tilt * x + bend * x * x;
    let drawn = |cut: &Cut, x: f64| {
        let above = cut.points.partition_point(|point| point.x < x);
        let (low, high) = (cut.points[above - 1].x, cut.points[above].x);
        smile(low) + (x - low) / (high - low) * (smile(high) - smile(low))
    };
    let nearest = |strike: &&f64| (*strike - start.settles_at()).abs() <= 25.0;
    let strikes = &day.prices(from).unwrap().strikes;
    let strike = *strikes.iter().find(nearest).unwrap();
    let x = standing.place(strike, start.forward).unwrap();
    let stood = Ahead::new(&start, standing);
    let off = SIDES.map(|side| {
        let price = |sigma| stood.price(side, strike, sigma).unwrap();
        price(drawn(&end, x)) - price(drawn(&start, x))
    });
    near(sums.lean, off[0] + off[1]);
    assert!(sums.lean > 0.0, "{sums:?}");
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
    let found = decay_of(&day);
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
    near(morning.lost, price(then) - price(now));
}
