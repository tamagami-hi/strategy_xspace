use super::*;
use crate::candles::frame::{OI, PRESENT, VOLUME};
use crate::greeks::black76;
use crate::whatif::average::Settling;

pub(crate) const RATE: f64 = 0.055;
pub(crate) const FORWARD: f64 = 25_012.0;
const STEP: f64 = 50.0;
const TICK: f64 = 0.05;

pub(crate) fn moment() -> Moment {
    Moment {
        tau: 1.6,
        years: 1.3 / 365.0,
        rate: RATE,
        index: 25_000.0,
        settling: Settling::Whole,
    }
}

pub(crate) fn smile(x: f64) -> f64 {
    0.0075 - 0.09 * x + 2.0 * x * x
}

pub(crate) fn cell(price: f64, volume: u64) -> Cell {
    let paise = (price * PAISE).round() as i64;
    Cell {
        flags: PRESENT | VOLUME | OI,
        open: paise,
        high: paise,
        low: paise,
        close: paise,
        volume,
        ..Cell::default()
    }
}

pub(crate) fn value(side: Side, forward: f64, strike: f64, moment: Moment, sigma: f64) -> f64 {
    let yearly = sigma * (moment.tau / moment.years).sqrt();
    black76(side, forward, strike, moment.years, moment.rate, yearly)
        .unwrap()
        .price
}

fn strikes() -> Vec<f64> {
    (-12..=12)
        .map(|at| 25_000.0 + f64::from(at) * STEP)
        .collect()
}

pub(crate) fn exact(forward: f64, moment: Moment, smile: impl Fn(f64) -> f64) -> Prices {
    let side = |side| {
        let priced = |strike: &f64| {
            let x = (strike / forward).ln() / moment.tau.sqrt();
            Some(value(side, forward, *strike, moment, smile(x)))
        };
        strikes().iter().map(priced).collect()
    };
    Prices {
        strikes: strikes(),
        calls: side(Side::Call),
        puts: side(Side::Put),
    }
}

pub(crate) fn chain(forward: f64, moment: Moment, smile: impl Fn(f64) -> f64) -> ChainFrame {
    let strikes = strikes();
    let side = |side| {
        strikes
            .iter()
            .map(|strike| {
                let x = (strike / forward).ln() / moment.tau.sqrt();
                let price = value(side, forward, *strike, moment, smile(x));
                cell((price / TICK).round() * TICK, 100)
            })
            .collect()
    };
    ChainFrame {
        timestamp_ms: 0,
        sequence: 0,
        spot: Cell::default(),
        vix: Cell::default(),
        strikes: strikes
            .iter()
            .map(|strike| (strike * PAISE) as i64)
            .collect(),
        calls: side(Side::Call),
        puts: side(Side::Put),
    }
}

fn read(frame: &ChainFrame) -> Result<Cut, NoCut> {
    cut(&Prices::traded(frame), moment())
}

#[test]
fn a_price_is_found_by_its_strike_and_a_strike_that_is_not_listed_has_none() {
    let prices = Prices {
        strikes: vec![24_900.0, 25_000.0, 25_050.0],
        calls: vec![Some(140.0), Some(80.0), None],
        puts: vec![Some(30.0), None, Some(95.0)],
    };
    assert_eq!(prices.price(Side::Call, 25_000.0), Some(80.0));
    assert_eq!(prices.price(Side::Put, 25_050.0), Some(95.0));
    assert_eq!(prices.price(Side::Put, 25_000.0), None, "untraded");
    for unlisted in [24_850.0, 24_950.0, 25_100.0] {
        assert_eq!(prices.price(Side::Call, unlisted), None, "{unlisted}");
    }
}

#[test]
fn a_chain_priced_from_a_known_smile_gives_that_smile_back_within_a_tick() {
    let frame = chain(FORWARD, moment(), smile);
    let cut = read(&frame).unwrap();
    assert!((cut.forward - FORWARD).abs() < 0.11, "{}", cut.forward);
    assert_eq!(cut.points.len(), 25);
    for point in &cut.points {
        let strike = cut.forward * (point.x * cut.moment.tau.sqrt()).exp();
        let side = match strike < cut.forward {
            true => Side::Put,
            false => Side::Call,
        };
        let known = value(side, FORWARD, strike, moment(), smile(point.x));
        let found = value(side, FORWARD, strike, moment(), point.sigma);
        assert!(
            (known - found).abs() < 1.5 * TICK,
            "{strike}: {known} {found}"
        );
    }
    assert!((cut.height - smile(0.0)).abs() < 2e-5, "{}", cut.height);
    assert!((cut.tilt - -0.09).abs() < 0.01, "{}", cut.tilt);
    let curve = 2.0 * cut.height.powi(2);
    assert!((cut.curve.unwrap() - curve).abs() < 3e-5, "{:?}", cut.curve);
    assert!(cut.forward_gap.unwrap().abs() < 0.11);
}

#[test]
fn between_two_strikes_the_smile_is_a_straight_line_and_outside_them_unknown() {
    let cut = read(&chain(FORWARD, moment(), smile)).unwrap();
    let (first, second) = (cut.points[3], cut.points[4]);
    let middle = cut.at((first.x + second.x) / 2.0).unwrap();
    assert!((middle - (first.sigma + second.sigma) / 2.0).abs() < 1e-12);
    assert_eq!(cut.at(first.x), Some(first.sigma));
    let (low, high) = (cut.points[0].x, cut.points[24].x);
    assert_eq!(cut.at(low), Some(cut.points[0].sigma));
    assert_eq!(cut.at(high), Some(cut.points[24].sigma));
    assert_eq!((cut.at(low - 1e-9), cut.at(high + 1e-9)), (None, None));
}

#[test]
fn a_strike_whose_volume_is_zero_or_unknown_is_not_read() {
    let mut frame = chain(FORWARD, moment(), smile);
    let whole = read(&frame).unwrap();
    frame.puts[4] = cell(900.0, 0);
    frame.puts[5] = Cell {
        flags: PRESENT,
        volume: 0,
        ..cell(900.0, 0)
    };
    let without = read(&frame).unwrap();
    assert_eq!(without.points.len(), whole.points.len() - 2);
    assert_eq!(without.forward, whole.forward);
    let kept: Vec<Point> = whole
        .points
        .iter()
        .enumerate()
        .filter(|(at, _)| ![4, 5].contains(at))
        .map(|(_, point)| *point)
        .collect();
    assert_eq!(without.points, kept);
}

#[test]
fn an_option_s_price_is_found_by_its_strike_wherever_the_list_starts() {
    let whole = Prices {
        strikes: vec![24_900.0, 24_950.0, 25_000.0],
        calls: vec![Some(181.0), Some(149.5), None],
        puts: vec![Some(54.0), Some(73.05), Some(96.0)],
    };
    let later = Prices {
        strikes: whole.strikes[1..].to_vec(),
        calls: whole.calls[1..].to_vec(),
        puts: whole.puts[1..].to_vec(),
    };
    for prices in [&whole, &later] {
        assert_eq!(prices.price(Side::Put, 24_950.0), Some(73.05));
        assert_eq!(prices.price(Side::Call, 24_950.0), Some(149.5));
        assert_eq!(prices.price(Side::Call, 25_000.0), None);
        assert_eq!(prices.price(Side::Put, 25_050.0), None);
    }
    assert_eq!(whole.price(Side::Put, 24_900.0), Some(54.0));
    assert_eq!(later.price(Side::Put, 24_900.0), None);
}

#[test]
fn a_stale_price_beside_a_moved_index_changes_the_cut_only_if_it_traded() {
    let moved = chain(FORWARD - 150.0, moment(), smile);
    let stale = chain(FORWARD, moment(), smile);
    let at = 8;
    let with = |volume| {
        let mut frame = moved.clone();
        frame.puts[at] = Cell {
            volume,
            ..stale.puts[at]
        };
        read(&frame).unwrap()
    };
    let clean = read(&moved).unwrap();
    let quiet = with(0);
    assert_eq!((quiet.forward, quiet.height), (clean.forward, clean.height));
    assert_eq!(quiet.points.len(), clean.points.len() - 1);
    let traded = with(100);
    assert_eq!(traded.points.len(), clean.points.len());
    assert!(traded.points[at].sigma < 0.8 * clean.points[at].sigma);
}

fn implied(frame: &ChainFrame, at: usize) -> f64 {
    let prices = Prices::traded(frame);
    let growth = (RATE * moment().years).exp();
    prices.strikes[at] + growth * (prices.calls[at].unwrap() - prices.puts[at].unwrap())
}

#[test]
fn the_forward_is_the_middle_of_the_five_strikes_whose_call_and_put_are_closest() {
    let mut frame = chain(FORWARD, moment(), smile);
    for (at, off) in [(10, 260), (11, -340), (12, 900), (13, 150), (14, -80)] {
        frame.calls[at].close += off;
    }
    let cut = read(&frame).unwrap();
    let mut five: Vec<f64> = (10..15).map(|at| implied(&frame, at)).collect();
    five.sort_by(f64::total_cmp);
    assert!((cut.forward - five[2]).abs() < 1e-9);
    let gap = implied(&frame, 12) - five[2];
    assert!((cut.forward_gap.unwrap() - gap).abs() < 1e-9 && gap > 5.0);
}

#[test]
fn with_fewer_than_five_strikes_traded_on_both_sides_the_forward_is_the_middle_of_those() {
    let mut frame = chain(FORWARD, moment(), smile);
    for (at, off) in [(11, 700), (12, 100), (13, 300), (14, 1_200)] {
        frame.calls[at].close += off;
    }
    let only = |held: &[usize]| {
        let mut frame = frame.clone();
        for at in (0..frame.calls.len()).filter(|at| !held.contains(at)) {
            let itm = match at < 12 {
                true => &mut frame.calls[at],
                false => &mut frame.puts[at],
            };
            itm.volume = 0;
        }
        read(&frame).unwrap().forward
    };
    let of = |at| implied(&frame, at);
    assert!((only(&[11, 12, 13, 14]) - (of(11) + of(13)) / 2.0).abs() < 1e-9);
    assert!((only(&[12, 13, 14]) - of(13)).abs() < 1e-9);
    assert!((only(&[13]) - of(13)).abs() < 1e-9);
}

#[test]
fn a_minute_without_a_forward_without_strikes_or_without_time_says_which() {
    let frame = chain(FORWARD, moment(), smile);
    let mut calls_alone = frame.clone();
    for put in &mut calls_alone.puts {
        put.volume = 0;
    }
    assert_eq!(read(&calls_alone), Err(NoCut::NoForward));
    let mut one_put = frame.clone();
    for put in &mut one_put.puts[..12] {
        put.volume = 0;
    }
    assert_eq!(read(&one_put), Err(NoCut::FewStrikes));
    let over = |tau, years| Moment {
        tau,
        years,
        rate: RATE,
        index: 25_000.0,
        settling: Settling::Whole,
    };
    let prices = Prices::traded(&frame);
    assert_eq!(cut(&prices, over(0.0, 1.0)), Err(NoCut::Expired));
    assert_eq!(cut(&prices, over(1.0, 0.0)), Err(NoCut::Expired));
    assert_eq!(cut(&Prices::default(), moment()), Err(NoCut::NoForward));
}

#[test]
fn the_tilt_of_a_bent_smile_is_its_slope_at_the_forward_however_the_strikes_lie() {
    let late = Moment {
        tau: 0.12,
        years: 0.07 / 365.0,
        ..moment()
    };
    let bent = |x: f64| 0.0075 - 0.03 * x + 14.0 * x * x;
    for off in [-20.0, -11.0, 0.0, 12.0, 23.0] {
        let prices = exact(25_000.0 + off, late, bent);
        let cut = super::cut(&prices, late).unwrap();
        assert!((cut.tilt - -0.03).abs() < 1e-6, "{} at {off}", cut.tilt);
    }
}

fn tilt_of(places: impl Iterator<Item = f64>, reach: f64) -> f64 {
    let sigma = |x: f64| match x.abs() < reach {
        true => 0.0075 - 0.1 * x + 6.0 * x * x,
        false => 0.03,
    };
    let points: Vec<Point> = places.map(|x| Point { x, sigma: sigma(x) }).collect();
    height_and_tilt(&points).unwrap().1
}

#[test]
fn the_tilt_is_read_from_every_strike_within_two_heights_of_the_forward() {
    let places = (-20..=20).map(|at| f64::from(at) * 0.002 + 0.0003);
    let within = tilt_of(places.clone(), 0.0155);
    assert!((within + 0.1).abs() < 1e-3, "{within}");
    let kinked_inside = tilt_of(places, 0.0135);
    assert!((kinked_inside + 0.1).abs() > 0.01, "{kinked_inside}");
}

#[test]
fn with_fewer_than_five_strikes_within_two_heights_the_tilt_is_read_from_the_nearest_five() {
    let places = (-8..=8).map(|at| f64::from(at) * 0.011 + 0.002);
    let five = tilt_of(places.clone(), 0.0245);
    assert!((five + 0.1).abs() < 1e-2, "{five}");
    let kinked_inside = tilt_of(places, 0.019);
    assert!((kinked_inside + 0.1).abs() > 0.02, "{kinked_inside}");
}

#[test]
fn with_four_strikes_the_tilt_is_read_from_those_four() {
    let mut prices = exact(FORWARD, moment(), smile);
    for at in (0..25).filter(|at| ![10, 12, 13, 15].contains(at)) {
        (prices.calls[at], prices.puts[at]) = (None, None);
    }
    let cut = cut(&prices, moment()).unwrap();
    assert_eq!(cut.points.len(), 4);
    assert!((cut.tilt - -0.09).abs() < 1e-6, "{}", cut.tilt);
}

#[test]
fn beyond_the_last_traded_strike_the_smile_is_held_level() {
    let moment = moment();
    let read = cut(&exact(FORWARD, moment, smile), moment).unwrap();
    let held = read.level_beyond();
    let (first, last) = (read.points[0], read.points[read.points.len() - 1]);
    for (x, sigma) in [(first.x - 0.2, first.sigma), (last.x + 0.2, last.sigma)] {
        assert_eq!(read.at(x), None);
        assert!((held.at(x).unwrap() - sigma).abs() < 1e-12);
    }
    assert_eq!(held.at(0.001), read.at(0.001));
    assert_eq!((held.height, held.tilt), (read.height, read.tilt));
}
