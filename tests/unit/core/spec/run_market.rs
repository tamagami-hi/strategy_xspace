use super::RunMarket;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{ltp_day, ltp_frame, named};
use crate::backtest::support::example;
use crate::costs::charges::Tables;
use crate::exchange::Exchange;
use crate::expr::{DataMode, Env, Underlying, Value, compile};
use crate::greeks::frame_pricing;
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE, reference, six_day_cases, unquoted_then_priced};
use crate::registry::table::Registry;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::view::straddle::{cheapest_straddle, straddle_at};
use crate::view::{View, nearest_strike};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::macros::{date, time};

const SECOND_MS: u64 = 1_000;

fn sessions() -> Vec<SessionRow> {
    vec![SessionRow {
        id: 11,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
    }]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }]
}

fn read_at(day: &Arc<DayColumns>, text: &str, seconds: &[u64]) -> Vec<Value> {
    let document = example();
    let registry = Registry::default();
    let (rates, sessions) = (rates(), sessions());
    let rules = DayRules {
        document: &document,
        date: day.date(),
        dte: None,
        nearest: None,
        lot: None,
        lot_sizes: &[],
        risk_free_rates: &rates,
        prior_range: None,
        sessions: &sessions,
        session_end: 0,
        session_close: time!(15:30),
        registry: &registry,
        in_run: None,
        session_open: 0,
        expressions: None,
        market_rows: &[],
        entries_end: None,
    };
    let strategy = Strategy::new(rules);
    let context = Context {
        date: day.date(),
        exchange: Exchange::Nse,
        close_second: 0,
        tables: Tables {
            charges: &[],
            plan: None,
        },
        model: Model::NEXT_TOUCH,
    };
    let sim = Sim::new(context, "NIFTY", 1, 1);
    let env = Env {
        parameters: Vec::new(),
        data_mode: Some(DataMode::PerSecond),
        underlying: Underlying::Index,
        leg_ids: Vec::new(),
    };
    let mut evaluator = compile(text, &env).unwrap().evaluator();
    let mut view = View::new(Arc::clone(day), &registry);
    let previous = BTreeMap::new();
    seconds
        .iter()
        .map(|second| {
            view.advance(*second);
            let market = RunMarket {
                strategy: &strategy,
                view: &view,
                sim: &sim,
                now: Moment {
                    second: *second,
                    realised: None,
                    vix: None,
                    vix_open: None,
                },
                tracks: &[],
                previous: &previous,
                named_vix: &[],
            };
            evaluator.step(&market, *second)
        })
        .collect()
}

fn every_second(day: &DayColumns) -> Vec<u64> {
    (0..day.len()).map(|frame| day.second(frame)).collect()
}

fn replay_atm_iv(day: &Arc<DayColumns>) -> Vec<Value> {
    let registry = Registry::default();
    let mut view = View::new(Arc::clone(day), &registry);
    view.advance(day.second(day.len() - 1));
    let (rates, sessions) = (rates(), sessions());
    view.captured()
        .map(|snapshot| {
            let iv = frame_pricing(&snapshot, &rates, &sessions)
                .ok()
                .and_then(|pricing| pricing.atm_iv(&snapshot));
            iv.map_or(Value::Unknown, Value::Number)
        })
        .collect()
}

#[test]
fn atm_iv_in_an_expression_is_the_replay_s_atm_iv_line_at_every_second() {
    let all = reference();
    let cases = six_day_cases(&all);
    let root = unquoted_then_priced(&cases, SIX_DAYS_MS);
    let day = DayColumns::open(
        root.path(),
        named("NIFTY"),
        date!(2026 - 10 - 28),
        &WIRE_ORDER,
    );
    let day = Arc::new(day.unwrap());
    let found = read_at(&day, "atm_iv", &every_second(&day));
    assert_eq!(found, replay_atm_iv(&day));
    assert_eq!(found[0], Value::Unknown);
    let known = found[1].number().unwrap();
    assert!((known - TWELVE).abs() < 5e-4, "{known}");
}

#[test]
fn straddles_follow_each_frame_s_own_axis_and_read_nothing_after_t() {
    let first = [(2_490_000, 10_000, 9_000), (2_500_000, 9_000, 9_500)];
    let later = [
        (2_500_000, 9_100, 9_400),
        (2_510_000, 8_000, 9_000),
        (2_520_000, 7_000, 0),
    ];
    let start = SIX_DAYS_MS - 3_600 * SECOND_MS;
    let (_root, day) = ltp_day(&[
        ltp_frame(start, 2_496_000, &first),
        ltp_frame(start + 5 * SECOND_MS, 2_512_000, &later),
    ]);
    let atm = |frame: usize| {
        let strikes = day.strikes(frame);
        let position = nearest_strike(strikes, day.spot(frame).unwrap()).unwrap();
        straddle_at(&day, frame, position)
    };
    let price = |paise: Option<i64>| paise.map_or(Value::Unknown, Value::Price);
    let at = start / SECOND_MS;
    let seconds = [at - 1, at, at + 3, at + 5];
    let atm_read = read_at(&day, r#"straddle("atm")"#, &seconds);
    let at_frame = [None, atm(0), atm(0), atm(1)];
    assert_eq!(atm_read, at_frame.map(price));
    assert_eq!(atm_read[1], Value::Price(18_500));
    assert_eq!(atm_read[3], Value::Price(17_000));
    let cheapest = |frame| cheapest_straddle(&day, frame).map(|(_, premium)| premium);
    let min_read = read_at(&day, r#"straddle("min")"#, &seconds);
    assert_eq!(
        min_read,
        [None, cheapest(0), cheapest(0), cheapest(1)].map(price)
    );
    let above = read_at(&day, r#"straddle("atm+1")"#, &seconds);
    assert_eq!(above, [None, None, None, None].map(price));
    let exact = read_at(&day, r#"straddle("strike:25000")"#, &seconds);
    assert_eq!(exact[2], Value::Price(18_500));
    assert_eq!(exact[3], Value::Price(18_500));
}
