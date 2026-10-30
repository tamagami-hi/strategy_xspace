use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{day_identity, fixtures, named, one_frame_day};
use crate::registry::table::Registry;
use crate::tables::Segment;
use crate::view::View;
use serde_json::Value;
use std::sync::Arc;
use time::macros::{date, time};

const PRECISION: f64 = 200.0 * f32::EPSILON as f64;
const TWELVE: f64 = 0.12;
const EXPIRY_MS: u64 = 1_793_700_600_000;
const SIX_DAYS_MS: u64 = EXPIRY_MS - 6 * 86_400_000;

fn reference() -> Vec<Value> {
    let text = std::fs::read_to_string(fixtures().join("greeks/black76.json")).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    parsed["cases"].as_array().unwrap().clone()
}

fn side_of(case: &Value) -> Side {
    match case["side"].as_str().unwrap() {
        "call" => Side::Call,
        _ => Side::Put,
    }
}

fn number(case: &Value, name: &str) -> f64 {
    case[name].as_f64().unwrap()
}

fn session(
    exchange: Exchange,
    close: time::Time,
    expiring: Option<time::Time>,
    from: Date,
) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: expiring,
        effective_from: from,
        verified: false,
    }
}

fn differing_closes() -> Vec<SessionRow> {
    vec![
        session(Exchange::Nse, time!(15:30), None, date!(2024 - 10 - 01)),
        session(Exchange::Nse, time!(15:40), None, date!(2026 - 08 - 03)),
        session(Exchange::Bse, time!(15:30), None, date!(2024 - 10 - 01)),
        session(Exchange::Bse, time!(15:50), None, date!(2026 - 08 - 03)),
        session(
            Exchange::Nse,
            time!(15:45),
            Some(time!(15:30)),
            date!(2026 - 12 - 07),
        ),
    ]
}

fn rate(from: Date, rate_ppb: i64) -> RiskFreeRateRow {
    RiskFreeRateRow {
        id: rate_ppb,
        effective_from: from,
        rate_ppb,
    }
}

#[test]
fn black76_matches_the_frozen_reference_to_the_precision_f32_allows() {
    let cases = reference();
    assert_eq!(cases.len(), 144);
    for case in &cases {
        let n = |name: &str| number(case, name);
        let found = black76(
            side_of(case),
            n("forward"),
            n("strike"),
            n("years"),
            n("rate"),
            n("sigma"),
        );
        let found = found.unwrap();
        let (forward, years) = (n("forward"), n("years"));
        let scales = [
            ("price", found.price, forward),
            ("delta", found.delta, 1.0),
            ("gamma", found.gamma, n("gamma").abs() + 1.0 / forward),
            ("theta", found.theta, n("theta").abs() + forward / 365.0),
            ("vega", found.vega, 0.01 * forward * years.sqrt()),
            ("rho", found.rho, 0.01 * years * forward),
        ];
        for (name, value, scale) in scales {
            let want = n(name);
            let off = (value - want).abs();
            assert!(
                off <= PRECISION * scale,
                "{name}: {value} for {want} in {case}"
            );
        }
    }
}

#[test]
fn iv_from_a_reference_price_gives_back_its_volatility() {
    let mut solved = 0;
    for case in reference()
        .iter()
        .filter(|case| number(case, "price") > 0.01)
    {
        let n = |name: &str| number(case, name);
        let iv = implied_volatility(
            side_of(case),
            n("forward"),
            n("strike"),
            n("years"),
            n("rate"),
            n("price"),
        );
        assert!((iv.unwrap() - n("sigma")).abs() < 5e-4, "{case}");
        solved += 1;
    }
    assert!(solved > 100, "{solved}");
    let call = |price| implied_volatility(Side::Call, 24_567.06, 24_250.0, 0.0164, 0.055, price);
    assert_eq!(call(0.0), Err(Unknown::Solver));
    assert_eq!(call(1.0), Err(Unknown::Solver));
    assert_eq!(call(30_000.0), Err(Unknown::OutsideBounds));
    assert_eq!(call(f64::NAN), Err(Unknown::Solver));
}

#[test]
fn time_to_expiry_is_calendar_time_from_the_frame_s_own_timestamp() {
    assert_eq!(MS_PER_YEAR, 31_536_000_000.0);
    assert_eq!(years_between(1_000, 1_000 + 86_400_000), Some(1.0 / 365.0));
    assert_eq!(years_between(1_000, 1_000), None);
    assert_eq!(years_between(1_001, 1_000), None);
}

#[test]
fn the_expiry_instant_is_the_close_in_force_of_the_contract_s_exchange() {
    let rows = differing_closes();
    let at = |exchange, expiry| expiry_instant_ms(expiry, exchange, &rows).map(|ms| ms / 1000);
    let october = date!(2026 - 10 - 29);
    assert_eq!(
        at(Exchange::Nse, october),
        Some(unix_second(october, time!(15:40)))
    );
    assert_eq!(
        at(Exchange::Bse, october),
        Some(unix_second(october, time!(15:50)))
    );
    let july = date!(2026 - 07 - 30);
    assert_eq!(
        at(Exchange::Bse, july),
        Some(unix_second(july, time!(15:30)))
    );
    let december = date!(2026 - 12 - 08);
    assert_eq!(
        at(Exchange::Nse, december),
        Some(unix_second(december, time!(15:30)))
    );
    assert_eq!(at(Exchange::Nse, date!(2024 - 09 - 30)), None);
}

fn opened(root: &str, underlying: &str, date: &str) -> Arc<DayColumns> {
    let day = crate::archive::support::day(root, underlying, date);
    let (root, underlying, date) = day_identity(day);
    Arc::new(DayColumns::open(&root, underlying, date, &WIRE_ORDER).unwrap())
}

#[test]
fn sensex_s_time_to_expiry_runs_to_bse_s_close_and_nifty_s_to_nse_s() {
    let ids = Registry::default();
    let rates = [rate(date!(2026 - 10 - 01), 52_500_000)];
    let rows = differing_closes();
    for (root, underlying, date, close) in [
        ("sensex", "SENSEX", "2026-10-29", time!(15:50)),
        ("archive", "NIFTY", "2026-10-29", time!(15:40)),
    ] {
        let mut view = View::new(opened(root, underlying, date), &ids);
        view.advance(unix_second(date!(2026 - 10 - 29), time!(09:15:02)));
        let chain = view.latest().unwrap();
        let pricing = frame_pricing(&chain, &rates, &rows).unwrap();
        let expiry = unix_second(chain.expiry_date(), close) * 1000;
        let years = (expiry - chain.timestamp_ms()) as f64 / MS_PER_YEAR;
        assert_eq!(pricing.years, years, "{underlying}");
        assert_eq!(
            (pricing.rate, pricing.risk_free_rate_id),
            (0.0525, 52_500_000)
        );
    }
}

#[test]
fn a_day_with_no_rate_in_force_or_no_session_has_no_iv_and_no_greeks() {
    let ids = Registry::default();
    let mut view = View::new(opened("archive", "NIFTY", "2026-10-29"), &ids);
    view.advance(unix_second(date!(2026 - 10 - 29), time!(09:15:02)));
    let chain = view.latest().unwrap();
    let later = [rate(date!(2026 - 10 - 30), 52_500_000)];
    let rows = differing_closes();
    assert_eq!(
        frame_pricing(&chain, &[], &rows),
        Err(Unknown::NoRiskFreeRate)
    );
    assert_eq!(
        frame_pricing(&chain, &later, &rows),
        Err(Unknown::NoRiskFreeRate)
    );
    let rates = [rate(date!(2026 - 10 - 01), 52_500_000)];
    assert_eq!(frame_pricing(&chain, &rates, &[]), Err(Unknown::NoSession));
    let pricing = frame_pricing(&chain, &rates, &rows).unwrap();
    for position in 0..chain.strikes().len() {
        for side in [Side::Call, Side::Put] {
            assert_eq!(
                pricing.greeks(&chain, side, position),
                Err(Unknown::OutsideBounds)
            );
        }
    }
}

fn quoted(price: f64) -> [i64; 2] {
    let paise = price * 100.0;
    [paise.floor() as i64, paise.ceil() as i64]
}

fn priced_archive(
    cases: &[&Value],
    timestamp_ms: u64,
    crossed: Option<i64>,
    nudged: Option<i64>,
) -> tempfile::TempDir {
    let mut strikes: Vec<i64> = cases
        .iter()
        .map(|c| (number(c, "strike") * 100.0) as i64)
        .collect();
    strikes.dedup();
    let price = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|c| c["side"] == side && (number(c, "strike") * 100.0) as i64 == strike)
            .unwrap();
        quoted(number(case, "price"))
    };
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend(timestamp_ms.to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(2_455_000i64.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for (side, offset) in [("call", 0), ("put", 16)] {
        for vector in 0..15 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                let nudge = if side == "put" && nudged == Some(*strike) {
                    500
                } else {
                    0
                };
                let [bid, ask] = price(side, *strike).map(|paise| paise + nudge);
                let swapped = side == "put" && crossed == Some(*strike);
                let value = match (vector, swapped) {
                    (5, false) | (7, true) => bid,
                    (7, false) => ask,
                    (5, true) => ask + 2,
                    _ => 1,
                };
                frame.extend(value.to_le_bytes());
            }
        }
        if offset == 0 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in &strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    one_frame_day("NIFTY", "2026-10-28", "2026-11-03", &frame)
}

fn six_day_cases(all: &[Value]) -> Vec<&Value> {
    all.iter()
        .filter(|c| {
            number(c, "forward") == 24_567.06
                && number(c, "years") == 6.0 / 365.0
                && number(c, "rate") == 0.055
                && number(c, "sigma") == TWELVE
        })
        .collect()
}

fn priced_day(
    cases: &[&Value],
    crossed: Option<i64>,
    nudged: Option<i64>,
) -> (tempfile::TempDir, Arc<DayColumns>) {
    let root = priced_archive(cases, SIX_DAYS_MS, crossed, nudged);
    let day = DayColumns::open(
        root.path(),
        named("NIFTY"),
        date!(2026 - 10 - 28),
        &WIRE_ORDER,
    );
    (root, Arc::new(day.unwrap()))
}

#[test]
fn a_frame_priced_by_black76_gives_back_its_forward_volatility_and_greeks() {
    let all = reference();
    let cases = six_day_cases(&all);
    assert_eq!(cases.len(), 6);
    let (_root, day) = priced_day(&cases, None, Some(2_425_000));
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(SIX_DAYS_MS / 1000);
    let chain = view.latest().unwrap();
    let rates = [rate(date!(2026 - 06 - 06), 55_000_000)];
    let pricing = frame_pricing(&chain, &rates, &differing_closes()).unwrap();
    assert_eq!(
        unix_second(date!(2026 - 11 - 03), time!(15:40)) * 1000,
        EXPIRY_MS
    );
    assert_eq!(pricing.years, 6.0 / 365.0);
    assert!(
        (pricing.forward_paise - 2_456_706.0).abs() < 1.0,
        "{}",
        pricing.forward_paise
    );
    let nudged = |case: &Value| case["side"] == "put" && number(case, "strike") == 24_250.0;
    for case in cases.iter().filter(|case| !nudged(case)) {
        let position = chain
            .position_of((number(case, "strike") * 100.0) as i64)
            .unwrap();
        let greeks = pricing.greeks(&chain, side_of(case), position).unwrap();
        assert!((greeks.iv - TWELVE).abs() < 5e-4, "{} {case}", greeks.iv);
        assert!(
            (greeks.delta - number(case, "delta")).abs() < 5e-4,
            "{} {case}",
            greeks.delta
        );
        let vega = number(case, "vega");
        assert!(
            (greeks.vega - vega).abs() < 1e-2 * vega.abs().max(0.01),
            "{} {case}",
            greeks.vega
        );
    }
}

#[test]
fn a_quote_that_cannot_give_an_iv_leaves_it_unknown() {
    let all = reference();
    let cases = six_day_cases(&all);
    let (_root, day) = priced_day(&cases, Some(2_485_000), None);
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(SIX_DAYS_MS / 1000);
    let chain = view.latest().unwrap();
    let rates = [rate(date!(2026 - 06 - 06), 55_000_000)];
    let mut pricing = frame_pricing(&chain, &rates, &differing_closes()).unwrap();
    pricing.forward_paise = 3_000_000.0;
    let deep = chain.position_of(2_425_000).unwrap();
    assert_eq!(
        pricing.greeks(&chain, Side::Call, deep),
        Err(Unknown::OutsideBounds)
    );
    pricing.forward_paise = 30_000.0;
    assert_eq!(
        pricing.greeks(&chain, Side::Call, deep),
        Err(Unknown::OutsideBounds)
    );
    assert_eq!(
        usable_mid(&chain, Side::Call, deep).map(|mid| mid > 0.0),
        Some(true)
    );
    let high = chain.position_of(2_485_000).unwrap();
    assert_eq!(usable_mid(&chain, Side::Put, high), None);
    assert!(usable_mid(&chain, Side::Call, high).is_some());
    assert_eq!(
        pricing.greeks(&chain, Side::Put, high),
        Err(Unknown::NoQuote)
    );
    let ninth = crate::archive::support::day("archive", "NIFTY", "2026-09-01");
    let (root, underlying, date) = day_identity(ninth);
    let columns = DayColumns::open(&root, underlying, date, &WIRE_ORDER).unwrap();
    let mut view = View::new(Arc::new(columns), &ids);
    view.advance(1_788_234_310);
    let zero_bid = view.latest().unwrap();
    assert_eq!(usable_mid(&zero_bid, Side::Put, 4), None);
    assert!(usable_mid(&zero_bid, Side::Put, 3).is_some());
}
