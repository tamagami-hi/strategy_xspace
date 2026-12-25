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

#[test]
fn the_forward_is_read_where_call_and_put_are_closest_among_strikes_that_traded_both() {
    let mut frame = chain(FORWARD, moment(), smile);
    frame.calls[12].volume = 0;
    let cut = read(&frame).unwrap();
    let prices = Prices::traded(&frame);
    let (call, put) = (prices.calls[13].unwrap(), prices.puts[13].unwrap());
    let expected = 25_050.0 + (RATE * moment().years).exp() * (call - put);
    assert!((cut.forward - expected).abs() < 1e-9);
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
fn the_tilt_is_read_within_one_usual_move_of_the_forward_and_from_its_neighbours_when_fewer() {
    let kinked = |x: f64| match x.abs() < 0.0078 {
        true => 0.0075 - 0.1 * x,
        false => 0.03,
    };
    let cut = read(&chain(FORWARD, moment(), kinked)).unwrap();
    assert!((cut.tilt - -0.1).abs() < 0.01, "{}", cut.tilt);
    let last = Moment {
        tau: 0.04,
        years: 0.04 / 365.0,
        rate: RATE,
        index: 25_000.0,
        settling: Settling::Whole,
    };
    let steep = |x: f64| 0.0075 - 0.02 * x;
    let frame = chain(FORWARD, last, steep);
    let cut = super::cut(&Prices::traded(&frame), last).unwrap();
    let below = cut.points.iter().rfind(|point| point.x < 0.0).unwrap();
    let above = cut.points.iter().find(|point| point.x >= 0.0).unwrap();
    let slope = (above.sigma - below.sigma) / (above.x - below.x);
    assert!((cut.tilt - slope).abs() < 1e-9, "{} for {slope}", cut.tilt);
}
