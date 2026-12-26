use super::{NORMAL_DENOMINATOR, NORMAL_NUMERATOR};
use std::f64::consts::LOG2_E;

pub const WIDE: usize = 8;
pub type Lanes = [f64; WIDE];

const TO_A_WHOLE: f64 = 6_755_399_441_055_744.0;
const LN_2_HIGH: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
const LN_2_LOW: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);
const EXPONENT_OF_ONE: u64 = 1023;
const MANTISSA: u32 = 52;
const EXP: [f64; 13] = [
    1.0 / 479_001_600.0,
    1.0 / 39_916_800.0,
    1.0 / 3_628_800.0,
    1.0 / 362_880.0,
    1.0 / 40_320.0,
    1.0 / 5_040.0,
    1.0 / 720.0,
    1.0 / 120.0,
    1.0 / 24.0,
    1.0 / 6.0,
    0.5,
    1.0,
    1.0,
];
const NOTHING_LEFT: f64 = 37.0;

pub fn each(of: impl Fn(usize) -> f64) -> Lanes {
    std::array::from_fn(of)
}

fn polynomial<const N: usize>(coefficients: &[f64; N], at: &Lanes) -> Lanes {
    let mut total = [0.0; WIDE];
    for coefficient in coefficients {
        total = each(|lane| total[lane] * at[lane] + coefficient);
    }
    total
}

fn exp(of: Lanes) -> Lanes {
    let moved = each(|lane| of[lane] * LOG2_E + TO_A_WHOLE);
    let whole = each(|lane| moved[lane] - TO_A_WHOLE);
    let rest = each(|lane| of[lane] - whole[lane] * LN_2_HIGH - whole[lane] * LN_2_LOW);
    let grown = polynomial(&EXP, &rest);
    let doubled = |lane: usize| moved[lane].to_bits().wrapping_add(EXPONENT_OF_ONE) << MANTISSA;
    each(|lane| grown[lane] * f64::from_bits(doubled(lane)))
}

fn normal(of: Lanes) -> Lanes {
    let away = of.map(f64::abs);
    let density = exp(each(|lane| -away[lane] * away[lane] / 2.0));
    let numerator = polynomial(&NORMAL_NUMERATOR, &away);
    let denominator = polynomial(&NORMAL_DENOMINATOR, &away);
    let tail = each(|lane| match away[lane] > NOTHING_LEFT {
        true => 0.0,
        false => density[lane] * numerator[lane] / denominator[lane],
    });
    each(|lane| match of[lane] > 0.0 {
        true => 1.0 - tail[lane],
        false => tail[lane],
    })
}

pub struct Asked<'a> {
    pub sign: f64,
    pub discount: f64,
    pub forward: &'a Lanes,
    pub strike: &'a Lanes,
    pub away: &'a Lanes,
    pub spread: &'a Lanes,
}

pub fn prices(asked: &Asked<'_>) -> Lanes {
    let Asked {
        sign,
        discount,
        forward,
        strike,
        away,
        spread,
    } = asked;
    let first = each(|lane| (away[lane] + spread[lane] * spread[lane] / 2.0) / spread[lane]);
    let near = normal(each(|lane| sign * first[lane]));
    let far = normal(each(|lane| sign * (first[lane] - spread[lane])));
    each(|lane| {
        let worth = forward[lane] * near[lane] - strike[lane] * far[lane];
        let price = sign * discount * worth;
        match price > 0.0 {
            true => price,
            false => 0.0,
        }
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/greeks/lanes.rs"]
mod tests;
