use super::*;
use ssp_core::archive::chain::assembly::ChainIdentity;
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::frame::{Cell, PRESENT};
use ssp_core::candles::path_day::{FrameGrid, MinuteCells, walked_minutes};
use ssp_core::clock::unix_second;
use ssp_core::exchange::Exchange;
use ssp_core::greeks::{MS_PER_YEAR, implied_volatility};
use ssp_core::tables::{RiskFreeRateRow, Segment, SessionRow};
use time::macros::{date, time};

const STRIKES: [i64; 3] = [2_410_000, 2_415_000, 2_420_000];
const MILLIS: u64 = 1_000;
const POINT_MS: u64 = 15_000;
const RATE_PPB: i64 = 55_000_000;
const RATE: f64 = 0.055;
const PAISE: f64 = 100.0;
const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;

type Ohlc = [i64; 4];

struct Minute {
    spot: Ohlc,
    calls: [Option<Ohlc>; 3],
    puts: [Option<Ohlc>; 3],
}

fn cell(ohlc: Option<Ohlc>) -> Cell {
    ohlc.map_or_else(Cell::default, |[open, high, low, close]| Cell {
        flags: PRESENT,
        open,
        high,
        low,
        close,
        ..Cell::default()
    })
}

fn start_ms(minute: usize) -> u64 {
    (unix_second(date!(2026 - 10 - 29), time!(09:15)) + 60 * minute as u64) * MILLIS
}

fn written(minutes: &[Minute]) -> DayColumns {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: date!(2026 - 10 - 29),
        expiry_date: date!(2026 - 11 - 03),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let cells: Vec<(Vec<Cell>, Vec<Cell>)> = minutes
        .iter()
        .map(|minute| {
            let side = |legs: &[Option<Ohlc>; 3]| legs.iter().map(|leg| cell(*leg)).collect();
            (side(&minute.calls), side(&minute.puts))
        })
        .collect();
    let walked: Vec<MinuteCells<'_>> = minutes
        .iter()
        .zip(&cells)
        .enumerate()
        .map(|(at, (minute, (calls, puts)))| MinuteCells {
            start_ms: start_ms(at),
            spot: cell(Some(minute.spot)),
            vix: Cell::default(),
            calls,
            puts,
        })
        .collect();
    walked_minutes(identity, &STRIKES, &walked, PATH_ORDER, FrameGrid::MINUTE)
}

fn one_strike(call: Ohlc, put: Ohlc) -> Minute {
    Minute {
        spot: [2_415_000; 4],
        calls: [None, Some(call), None],
        puts: [None, Some(put), None],
    }
}

fn answered(answer: &Value) -> [Value; 4] {
    ["open", "high", "low", "value"].map(|field| answer[field].clone())
}

#[test]
fn a_straddle_minute_pairs_the_call_low_with_the_put_high_and_the_call_high_with_the_put_low() {
    let day = written(&[one_strike([100, 130, 90, 120], [80, 95, 60, 70])]);
    let points = straddle_points(&day, StraddlePick::Strike(STRIKES[1]));
    assert_eq!(points, [Some(180), Some(185), Some(190), Some(190)]);
    let answer = bars(&points);
    assert_eq!(
        answered(&answer),
        [json!([180]), json!([190]), json!([180]), json!([190])]
    );
}

#[test]
fn the_atm_straddle_takes_each_points_strike_from_that_points_spot() {
    let minute = Minute {
        spot: [2_415_000, 2_418_000, 2_412_000, 2_416_000],
        calls: [
            Some([9_000, 9_500, 8_000, 8_800]),
            Some([6_000, 6_600, 5_200, 6_100]),
            Some([3_500, 4_000, 3_000, 3_600]),
        ],
        puts: [
            Some([3_000, 3_400, 2_500, 2_900]),
            Some([5_000, 5_600, 4_300, 4_900]),
            Some([8_000, 8_700, 7_200, 7_800]),
        ],
    };
    let day = written(&[minute]);
    let points = straddle_points(&day, StraddlePick::Atm(0));
    assert_eq!(
        points,
        [Some(11_000), Some(11_400), Some(11_200), Some(11_000)]
    );
    assert_eq!(
        answered(&bars(&points)),
        [
            json!([11_000]),
            json!([11_400]),
            json!([11_000]),
            json!([11_000])
        ]
    );
    assert_eq!(atm_closes(&day), [Some(STRIKES[1])]);
}

#[test]
fn a_minute_with_a_leg_missing_is_unknown_and_the_next_stands_on_its_own() {
    let missing = Minute {
        calls: [None; 3],
        ..one_strike([100, 130, 90, 120], [80, 95, 60, 70])
    };
    let day = written(&[missing, one_strike([110, 140, 100, 105], [70, 80, 50, 75])]);
    let answer = bars(&straddle_points(&day, StraddlePick::Strike(STRIKES[1])));
    assert_eq!(
        answered(&answer),
        [
            json!([null, 180]),
            json!([null, 190]),
            json!([null, 180]),
            json!([null, 180])
        ]
    );
}

#[test]
fn a_bar_needs_its_open_and_close_and_takes_its_extremes_from_the_points_known() {
    assert_eq!(
        bar_of(&[Some(5), None, Some(9), Some(7)]),
        [Some(5), Some(9), Some(5)]
    );
    assert_eq!(
        bar_of(&[Some(5), Some(3), None, Some(7)]),
        [Some(5), Some(7), Some(3)]
    );
    assert_eq!(bar_of(&[None, Some(9), Some(3), Some(7)]), [None; 3]);
    assert_eq!(bar_of(&[Some(5), Some(9), Some(3), None]), [None; 3]);
    let answer = bars(&[None, Some(9), Some(3), Some(7)]);
    assert_eq!(answer["value"], json!([7]));
    assert_eq!(answer["open"], json!([null]));
}

fn rows() -> (Vec<RiskFreeRateRow>, Vec<SessionRow>) {
    let rate = RiskFreeRateRow {
        id: 7,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: RATE_PPB,
    };
    let session = SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    };
    (vec![rate], vec![session])
}

const PRICED_CALLS: [Ohlc; 3] = [
    [16_500, 17_800, 15_500, 17_000],
    [13_900, 15_100, 12_900, 14_400],
    [11_600, 12_700, 10_600, 12_100],
];
const PRICED_PUTS: [Ohlc; 3] = [
    [11_500, 12_500, 10_300, 11_000],
    [13_900, 14_900, 12_700, 13_400],
    [16_600, 17_600, 15_400, 16_100],
];

fn priced_minute() -> Minute {
    Minute {
        spot: [2_415_000, 2_417_500, 2_413_000, 2_416_000],
        calls: PRICED_CALLS.map(Some),
        puts: PRICED_PUTS.map(Some),
    }
}

fn at_point(ohlc: Ohlc, point: usize, side: Side) -> f64 {
    let field = match (point, side) {
        (1, Side::Call) | (2, Side::Put) => 2,
        (2, Side::Call) | (1, Side::Put) => 1,
        (point, _) => point,
    };
    ohlc[field] as f64
}

fn black76_iv(point: usize, side: Side, k: usize) -> f64 {
    let stamp = start_ms(0) + POINT_MS * (point as u64 + 1);
    let expiry = unix_second(date!(2026 - 11 - 03), time!(15:30)) * MILLIS;
    let years = (expiry - stamp) as f64 / MS_PER_YEAR;
    let parity = |k: usize| {
        at_point(PRICED_CALLS[k], point, Side::Call) - at_point(PRICED_PUTS[k], point, Side::Put)
    };
    let nearest = (0..STRIKES.len())
        .min_by(|a, b| parity(*a).abs().total_cmp(&parity(*b).abs()))
        .unwrap();
    let forward = STRIKES[nearest] as f64 + (RATE * years).exp() * parity(nearest);
    let legs = match side {
        Side::Call => PRICED_CALLS,
        Side::Put => PRICED_PUTS,
    };
    let price = at_point(legs[k], point, side);
    let strike = STRIKES[k] as f64;
    let iv = implied_volatility(
        side,
        forward / PAISE,
        strike / PAISE,
        years,
        RATE,
        price / PAISE,
    );
    iv.unwrap()
}

fn hundredths(iv: f64) -> i64 {
    (iv * HUNDREDTHS_OF_A_PERCENT).round() as i64
}

fn black76_by_hand(point: usize, side: Side, k: usize) -> i64 {
    hundredths(black76_iv(point, side, k))
}

fn atm_iv_by_hand(point: usize, k: usize) -> Option<i64> {
    let mean = (black76_iv(point, Side::Call, k) + black76_iv(point, Side::Put, k)) / 2.0;
    Some(hundredths(mean))
}

#[test]
fn each_iv_point_is_black76_on_that_points_own_prices_and_forward() {
    let (rates, sessions) = rows();
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    for side in [Side::Call, Side::Put] {
        let of = IvOf::Option {
            side,
            strike: STRIKES[1],
        };
        let points = iv_points(written(&[priced_minute()]), of, pricing);
        let ivs: Vec<Option<i64>> = points.iter().map(|(iv, _)| iv.ok()).collect();
        let by_hand: Vec<Option<i64>> = (0..POINTS)
            .map(|point| Some(black76_by_hand(point, side, 1)))
            .collect();
        assert_eq!(ivs, by_hand, "{side:?}");
        let low = by_hand.iter().flatten().min().copied();
        let high = by_hand.iter().flatten().max().copied();
        assert_ne!(low, high, "{side:?}");
        assert_eq!(
            answered(&bars(&ivs)),
            [
                json!([by_hand[0]]),
                json!([high]),
                json!([low]),
                json!([by_hand[3]])
            ],
            "{side:?}"
        );
    }
    let atm = iv_points(written(&[priced_minute()]), IvOf::Atm, pricing);
    for (point, (iv, strike)) in atm.iter().enumerate() {
        assert_eq!(*strike, Some(STRIKES[1]), "{point}");
        assert_eq!(iv.ok(), atm_iv_by_hand(point, 1), "{point}");
    }
}

fn moving_minute() -> Minute {
    Minute {
        spot: [2_415_000, 2_418_000, 2_412_000, 2_416_000],
        ..priced_minute()
    }
}

#[test]
fn the_atm_iv_takes_each_points_strike_from_that_points_spot() {
    let (rates, sessions) = rows();
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let atm = [1, 0, 2, 1];
    let points = iv_points(written(&[moving_minute()]), IvOf::Atm, pricing);
    let ivs: Vec<Option<i64>> = points.iter().map(|(iv, _)| iv.ok()).collect();
    let by_hand: Vec<Option<i64>> = atm
        .iter()
        .enumerate()
        .map(|(point, k)| atm_iv_by_hand(point, *k))
        .collect();
    assert_eq!(ivs, by_hand);
    let strikes: Vec<Option<i64>> = points.iter().map(|(_, strike)| *strike).collect();
    assert_eq!(strikes, atm.map(|k| Some(STRIKES[k])));
}

#[test]
fn an_iv_point_black76_cannot_price_names_its_cause() {
    let (_, sessions) = rows();
    let pricing = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    let of = IvOf::Option {
        side: Side::Call,
        strike: STRIKES[1],
    };
    let points = iv_points(written(&[priced_minute()]), of, pricing);
    assert_eq!(
        points,
        vec![(Err("no_risk_free_rate"), Some(STRIKES[1])); POINTS]
    );
}
