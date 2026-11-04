const FLAT_TAIL: f64 = 37.0;
const SERIES_LIMIT: f64 = 2.5;
const SERIES_EPSILON: f64 = 1e-18;
const MILLS_TERMS: u32 = 200;
const SPLIT_SCALE: f64 = 16.0;
const SQRT_TWO_PI: f64 = 2.5066282746310002;
const LANCZOS_G: f64 = 7.0;
const LANCZOS: [f64; 9] = [
    0.9999999999998099,
    676.5203681218851,
    -1259.1392167224028,
    771.3234287776531,
    -176.6150291621406,
    12.507343278686905,
    -0.13857109526572012,
    9.984369578019572e-6,
    1.5056327351493116e-7,
];
const HALF_LN_TWO_PI: f64 = 0.9189385332046727;
const FRACTION_STEPS: usize = 500;
const FRACTION_FLOOR: f64 = 1e-300;
const FRACTION_EPSILON: f64 = 1e-16;
const BISECTION_STEPS: usize = 200;

pub fn normal_cdf(x: f64) -> f64 {
    let tail = lower_tail(x.abs());
    if x > 0.0 { 1.0 - tail } else { tail }
}

pub fn normal_quantile(share: f64) -> Option<f64> {
    in_open_unit(share)?;
    if share > 0.5 {
        return normal_quantile(1.0 - share).map(|z| -z);
    }
    Some(bisect(-FLAT_TAIL, 0.0, |z| normal_cdf(z) < share))
}

pub fn regularised_beta(x: f64, a: f64, b: f64) -> Option<f64> {
    if !(0.0..=1.0).contains(&x) || a <= 0.0 || b <= 0.0 {
        return None;
    }
    if x == 0.0 || x == 1.0 {
        return Some(x);
    }
    let ln_front = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (-x).ln_1p();
    let front = ln_front.exp();
    Some(if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(x, a, b) / a
    } else {
        1.0 - front * beta_fraction(1.0 - x, b, a) / b
    })
}

pub fn beta_quantile(share: f64, a: f64, b: f64) -> Option<f64> {
    in_open_unit(share)?;
    regularised_beta(0.5, a, b)?;
    Some(bisect(0.0, 1.0, |x| {
        regularised_beta(x, a, b).is_some_and(|found| found < share)
    }))
}

fn in_open_unit(share: f64) -> Option<f64> {
    (share > 0.0 && share < 1.0).then_some(share)
}

fn lower_tail(distance: f64) -> f64 {
    if distance > FLAT_TAIL {
        return 0.0;
    }
    if distance < SERIES_LIMIT {
        return 0.5 - density(distance) * taylor(distance);
    }
    let fraction = (1..=MILLS_TERMS)
        .rev()
        .fold(distance, |built, step| distance + f64::from(step) / built);
    density(distance) / fraction
}

fn density(distance: f64) -> f64 {
    let coarse = (distance * SPLIT_SCALE).trunc() / SPLIT_SCALE;
    let rest = (distance - coarse) * (distance + coarse);
    (-coarse * coarse / 2.0).exp() * (-rest / 2.0).exp() / SQRT_TWO_PI
}

fn taylor(distance: f64) -> f64 {
    let (mut term, mut total, mut odd) = (distance, distance, 1.0);
    while term > SERIES_EPSILON * total {
        odd += 2.0;
        term *= distance * distance / odd;
        total += term;
    }
    total
}

fn ln_gamma(value: f64) -> f64 {
    let shifted = value - 1.0;
    let series = LANCZOS
        .iter()
        .enumerate()
        .skip(1)
        .fold(LANCZOS[0], |total, (place, coefficient)| {
            total + coefficient / (shifted + place as f64)
        });
    let base = shifted + LANCZOS_G + 0.5;
    HALF_LN_TWO_PI + (shifted + 0.5) * base.ln() - base + series.ln()
}

fn beta_fraction(x: f64, a: f64, b: f64) -> f64 {
    let floored = |value: f64| {
        if value.abs() < FRACTION_FLOOR {
            FRACTION_FLOOR
        } else {
            value
        }
    };
    let (sum, above, below) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 / floored(1.0 - sum * x / above);
    let mut found = d;
    for step in 1..=FRACTION_STEPS {
        let m = step as f64;
        let double = 2.0 * m;
        let even = m * (b - m) * x / ((below + double) * (a + double));
        d = 1.0 / floored(1.0 + even * d);
        c = floored(1.0 + even / c);
        found *= d * c;
        let odd = -(a + m) * (sum + m) * x / ((a + double) * (above + double));
        d = 1.0 / floored(1.0 + odd * d);
        c = floored(1.0 + odd / c);
        let delta = d * c;
        found *= delta;
        if (delta - 1.0).abs() < FRACTION_EPSILON {
            break;
        }
    }
    found
}

fn bisect(mut low: f64, mut high: f64, is_below: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..BISECTION_STEPS {
        let middle = (low + high) / 2.0;
        if middle == low || middle == high {
            break;
        }
        if is_below(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/distribution.rs"]
mod tests;
