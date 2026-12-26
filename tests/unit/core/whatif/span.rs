use super::*;
use crate::clock::unix_second;
use crate::whatif::cut::tests::value;
use crate::whatif::decay::tests::{judged, market, near};
use crate::whatif::nights::{evening, morning};
use time::Time;
use time::macros::time;

fn seconds(day: &Judged, times: (Time, Time)) -> (u64, u64) {
    let at = |time| unix_second(day.day.date, time);
    (at(times.0), at(times.1))
}

fn passed(day: &Judged, times: (Time, Time)) -> BTreeMap<Strikes, Sums> {
    let span = Span::of(day, seconds(day, times)).unwrap();
    span.passed(SIMPLE, &mut Missed::new())
}

fn nearest(span: &Span<'_>) -> f64 {
    let away = |strike: &&f64| (**strike - span.start.settles_at()).abs() <= 25.0;
    *span.then.strikes.iter().find(away).unwrap()
}

fn between(cut: &Cut, x: f64, read: impl Fn(f64) -> f64) -> f64 {
    let above = cut.points.partition_point(|point| point.x < x);
    let (low, high) = (cut.points[above - 1].x, cut.points[above].x);
    read(low) + (x - low) / (high - low) * (read(high) - read(low))
}

#[test]
fn a_part_sums_the_real_price_less_the_predicted_and_what_time_alone_took() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let times = (time!(9:30), time!(11:20));
    let span = Span::of(&day, seconds(&day, times)).unwrap();
    let sums = passed(&day, times)[&Strikes::AtTheMoney];
    let (start, end, strike) = (&span.start, &span.end, nearest(&span));
    let price = |prices: &Prices| -> f64 {
        let sides = SIDES.map(|side| prices.price(side, strike).unwrap());
        sides.iter().sum()
    };
    let straddle = |forward: f64, moment, sigma| -> f64 {
        let sides = SIDES.map(|side| value(side, forward, strike, moment, sigma));
        sides.iter().sum()
    };
    let x = |forward: f64, tau: f64| (strike / forward).ln() / tau.sqrt();
    let kept = start.at(x(start.forward, start.moment.tau)).unwrap();
    let moved = start.at(x(end.forward, end.moment.tau)).unwrap();
    let real = price(span.now);
    near(sums.traded.lost, price(span.then) - real);
    for (rule, sigma) in [moved, kept].into_iter().enumerate() {
        let predicted = straddle(end.forward, end.moment, sigma);
        near(sums.traded.errors[rule], real - predicted);
    }
    near(sums.movement, (end.forward / start.forward).ln());
    let usual = start.height * start.moment.tau.sqrt();
    near(sums.heights, sums.movement / usual);
    let first = straddle(start.forward, start.moment, kept);
    let back = |sigma| straddle(start.forward, end.moment, sigma);
    let place = x(start.forward, end.moment.tau);
    let stood = start.at(place).unwrap();
    near(sums.time[0], first - back(stood));
    near(sums.time[1], first - back(kept));
    assert_eq!((sums.clock, sums.traded.clock), (sums.time, sums.time));
    let there = end.at(place).unwrap();
    let read = between(end, place, |x| start.at(x).unwrap());
    let its_own = end.at(x(end.forward, end.moment.tau)).unwrap();
    near(sums.errors[0], back(there) - back(read));
    near(sums.errors[1], back(its_own) - back(kept));
    near(sums.time_value, first - (start.forward - strike).abs());
}

#[test]
fn further_out_are_the_options_one_to_two_heights_away_on_their_own_side() {
    let mut held = market(1.0);
    held.market.untraded_in = 3;
    let day = judged(&held, 1);
    let times = (time!(11:20), time!(13:25));
    let span = Span::of(&day, seconds(&day, times)).unwrap();
    let (start, end) = (&span.start, &span.end);
    let (mut wanted, mut traded, mut lost) = (0, 0, 0.0);
    for strike in &span.then.strikes {
        let heights = start.place(*strike).unwrap() / start.height;
        let side = if heights < 0.0 { Side::Put } else { Side::Call };
        let there = span.standing.place(*strike, start.forward).unwrap();
        let reached = [start, end].iter().all(|cut| cut.at(there).is_some());
        let before = span.then.price(side, *strike);
        if let Some(before) = before.filter(|_| (1.0..=2.0).contains(&heights.abs()) && reached) {
            wanted += 1;
            if let Some(after) = span.now.price(side, *strike) {
                traded += 1;
                lost += before - after;
            }
        }
    }
    let found = passed(&day, times)[&Strikes::FurtherOut];
    assert!(1 < traded && traded < wanted, "{traded} of {wanted}");
    assert_eq!((found.options, found.traded.options), (wanted, traded));
    near(found.traded.lost, lost);
    near(found.movement, (end.forward / start.forward).ln());
    near(
        found.heights,
        found.movement / (start.height * start.moment.tau.sqrt()),
    );
}

#[test]
fn which_options_are_judged_does_not_hang_on_what_traded_at_the_end() {
    let held = market(1.0);
    let day = judged(&held, 0);
    let (from, to) = seconds(&day, (time!(9:30), time!(15:30)));
    let span = Span::of(&day, (from, to)).unwrap();
    let strike = nearest(&span);
    let mut now = span.now.clone();
    let at = now.strikes.iter().position(|held| *held == strike).unwrap();
    now.calls[at] = None;
    let of = |now| Span {
        start: span.start.clone(),
        end: span.end.clone(),
        now,
        ..span
    };
    let missed = &mut Missed::new();
    let whole = of(span.now).passed(SIMPLE, missed)[&Strikes::AtTheMoney];
    let sums = of(&now).passed(SIMPLE, missed)[&Strikes::AtTheMoney];
    assert_eq!((sums.options, sums.errors), (whole.options, whole.errors));
    assert_eq!((sums.time, sums.clock), (whole.time, whole.clock));
    assert_eq!((whole.traded.options, sums.traded.options), (2, 1));
    assert!(sums.traded.clock[0] < whole.traded.clock[0]);
    let names: Vec<&str> = missed.keys().map(String::as_str).collect();
    assert_eq!(names, ["contract_moved_outside_the_smile"]);
}

#[test]
fn an_option_that_traded_and_lies_outside_the_first_smile_is_counted_by_name() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let span = Span::of(&day, seconds(&day, (time!(9:30), time!(11:20)))).unwrap();
    let height = span.start.height;
    let cut_to = |kept: &dyn Fn(f64) -> bool| {
        let points = span.start.points.iter().copied();
        Cut {
            points: points.filter(|point| kept(point.x / height)).collect(),
            ..span.start.clone()
        }
    };
    let of = |start: Cut, end: Cut| {
        let (then, now) = (span.then, span.then);
        let standing = span.standing;
        let mut missed = Missed::new();
        let found = Span {
            start,
            end,
            standing,
            then,
            now,
        }
        .passed(SIMPLE, &mut missed);
        (found, missed)
    };
    let (whole, none) = of(span.start.clone(), span.end.clone());
    assert!(none.is_empty(), "{none:?}");
    let every = whole[&Strikes::FurtherOut].options;
    let narrow = || cut_to(&|heights| heights.abs() <= 1.5);
    let (found, missed) = of(narrow(), span.end.clone());
    let read = found[&Strikes::FurtherOut].options;
    assert!(0 < read && read < every, "{read} of {every}");
    let outside = missed["contract_outside_the_smile"];
    assert_eq!(outside, u64::from(every - read));

    let (found, missed) = of(cut_to(&|heights| heights > 0.5), span.end.clone());
    assert!(!found.contains_key(&Strikes::AtTheMoney));
    assert_eq!(missed["no_pair_at_the_money"], 1);
    assert!(missed["contract_outside_the_smile"] > 2);

    let moved = Cut {
        forward: span.end.forward * (0.4 * height * span.start.moment.tau.sqrt()).exp(),
        ..span.end.clone()
    };
    let (found, missed) = of(narrow(), moved);
    let out = found[&Strikes::FurtherOut];
    assert!(out.traded.options < out.options, "{out:?}");
    let moved = missed["contract_moved_outside_the_smile"];
    assert_eq!(moved, u64::from(out.options - out.traded.options));

    let bent = Cut {
        curve: Some(-0.4 * height),
        ..span.start.clone()
    };
    let (found, missed) = of(bent, span.end.clone());
    let (found, whole) = (found[&Strikes::FurtherOut], whole[&Strikes::FurtherOut]);
    assert_eq!((found.options, found.errors), (every, whole.errors));
    assert_eq!((found.time, found.traded), (whole.time, whole.traded));
    let without = missed["contract_without_a_lean"];
    assert!(0 < without && without < u64::from(every), "{missed:?}");
    assert_ne!(found.lean, whole.lean);
}

#[test]
fn a_bent_smile_read_between_wide_strikes_is_no_error_of_the_clock() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let (from, to) = seconds(&day, (time!(15:00), time!(15:15)));
    let span = Span::of(&day, (from, to)).unwrap();
    let (start, moment) = (span.start.clone(), span.end.moment);
    let smile = |x: f64| start.height + 4.0 * x * x;
    let strikes = span.then.strikes.clone();
    let read = |forward: f64, moment: Moment| Cut {
        moment,
        forward,
        points: strikes
            .iter()
            .filter_map(|strike| {
                let x = moment.place(*strike, forward)?;
                Some(Point { x, sigma: smile(x) })
            })
            .collect(),
        ..start.clone()
    };
    for moved in [-0.004, -0.0025, 0.0, 0.0025, 0.004] {
        let span = Span {
            start: read(start.forward, start.moment),
            end: read(start.forward * f64::exp(moved), moment),
            ..span
        };
        let sums = span.passed(SIMPLE, &mut Missed::new())[&Strikes::AtTheMoney];
        let off = sums.errors[0] / sums.clock[0];
        assert!(off.abs() < 0.02, "{moved}: {off}");
    }
}

#[test]
fn the_forward_at_the_end_is_the_options_own_not_the_index_s() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let times = (time!(9:30), time!(11:20));
    let (_, end) = seconds(&day, times);
    let shifted = day.minutes.within(0, u64::MAX).map(|(second, price)| {
        let off = if second == end { 27.0 } else { 0.0 };
        (second, price + off)
    });
    let mut away = judged(&held, 1);
    away.minutes = crate::whatif::spot::Minutes::of_closes(shifted);
    let of = |day: &Judged| passed(day, times)[&Strikes::AtTheMoney];
    for rule in 0..RULES.len() {
        near(of(&away).errors[rule], of(&day).errors[rule]);
        near(of(&away).traded.errors[rule], of(&day).traded.errors[rule]);
    }
}

#[test]
fn over_night_the_evening_s_own_clock_runs_on_to_the_next_morning() {
    let held = market(1.0);
    let (eve, day) = (judged(&held, 0), judged(&held, 1));
    let (evening, morning) = (evening(&eve).unwrap(), morning(&day).unwrap());
    let span = Span::over_night(&evening, &morning).unwrap();
    let second = day.hours.open + 300;
    let (close, left) = (eve.clock().left(eve.hours.close), eve.clock().left(second));
    assert_eq!((span.start.moment.tau, span.end.moment.tau), (close, left));
    assert_eq!(span.standing.tau, left);
    assert!(close > left);
    assert_eq!(span.then, eve.prices(eve.hours.close).unwrap());
    assert_eq!(span.now, day.prices(second).unwrap());
}

#[test]
fn the_lean_is_what_the_reading_alone_adds_to_a_smooth_smile_that_stands_still() {
    let held = market(1.0);
    let day = judged(&held, 1);
    let times = (time!(15:00), time!(15:15));
    let span = Span::of(&day, seconds(&day, times)).unwrap();
    let (start, end, strike) = (&span.start, &span.end, nearest(&span));
    let sums = passed(&day, times)[&Strikes::AtTheMoney];
    let bend = start.curve.unwrap() / start.height.powi(2);
    let smile = |x: f64| start.height + start.tilt * x + bend * x * x;
    let x = span.standing.place(strike, start.forward).unwrap();
    let stood = Ahead::new(start, span.standing);
    let first = |x: f64| between(start, x, smile);
    let off = SIDES.map(|side| {
        let price = |sigma| stood.price(side, strike, sigma).unwrap();
        price(between(end, x, smile)) - price(between(end, x, first))
    });
    near(sums.lean, off[0] + off[1]);
    assert!(sums.lean < 0.0, "{sums:?}");
}
