use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::backtest::support::edited;
use crate::calendar::market::Unannualised;
use crate::candles::iv::{CandleIv, IvForm};
use crate::candles::read::read_chain;
use crate::candles::support::{OVERLAP_CHAIN, ohlc, place};
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::exchange::Exchange;
use crate::expr::{DataMode, Env, Underlying, Value, compile};
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE, number, reference, six_day_cases};
use crate::registry::table::Registry;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::run_market::RunMarket;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::view::View;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use time::macros::{date, time};

const OPEN_29: u64 = 1_793_245_500;
const OVERLAP: [i64; 5] = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];
const REFERENCE: [i64; 3] = [2_425_000, 2_455_000, 2_485_000];

struct Frame {
    second: u64,
    spot: i64,
    calls: Vec<i64>,
    puts: Vec<i64>,
}

fn encoded(frame: &Frame, strikes: &[i64]) -> Vec<u8> {
    let mut bytes = 1u32.to_le_bytes().to_vec();
    bytes.extend((frame.second * 1_000).to_le_bytes());
    bytes.extend(0u64.to_le_bytes());
    bytes.extend(frame.spot.to_le_bytes());
    bytes.extend(1_234i64.to_le_bytes());
    for (side, prices) in [(0, &frame.calls), (1, &frame.puts)] {
        for vector in 0..15 {
            bytes.extend((strikes.len() as u64).to_le_bytes());
            for price in prices {
                let value = if vector == 0 { *price } else { 0 };
                bytes.extend(value.to_le_bytes());
            }
        }
        if side == 0 {
            bytes.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                bytes.extend(strike.to_le_bytes());
            }
        }
    }
    bytes
}

struct Bench {
    _root: tempfile::TempDir,
    days: Arc<SourceDays>,
    seconds: Vec<u64>,
    registry: Registry,
    sessions: Vec<SessionRow>,
    rates: Vec<RiskFreeRateRow>,
    state: Mutex<Expressions>,
    document: Document,
}

impl Bench {
    fn new(date: &str, strikes: &[i64], frames: &[Frame], iv: Option<CandleIv>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let records: Vec<Vec<u8>> = frames.iter().map(|f| encoded(f, strikes)).collect();
        let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
        write_day_file(root.path(), "NIFTY", date, "2026-11-03", &records);
        let on = parse_date(date).unwrap();
        let chain = DayColumns::open(root.path(), named("NIFTY"), on, &WIRE_ORDER).unwrap();
        let days = SourceDays::new(on, Some(chain), Vec::new());
        let days = match iv {
            Some(iv) => days.with_candle_iv(iv),
            None => days,
        };
        let document = edited(|doc| {
            doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:00:00"] });
            doc["entry"] = json!({ "type": "condition", "expr": "atm_iv > 5", "max_entries": 1 });
        });
        Self {
            _root: root,
            days: Arc::new(days),
            seconds: frames.iter().map(|frame| frame.second).collect(),
            registry: Registry::default(),
            sessions: vec![SessionRow {
                id: 1,
                exchange: Exchange::Nse,
                segment: Segment::Fo,
                open: time!(09:15),
                close: time!(15:40),
                expiring_index_close: None,
                effective_from: date!(2026 - 08 - 03),
                verified: false,
                on_date: None,
            }],
            rates: Vec::new(),
            state: Mutex::new(Expressions::of(&document).unwrap().unwrap()),
            document,
        }
    }

    fn rated(mut self) -> Self {
        self.rates = vec![RiskFreeRateRow {
            id: 7,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        }];
        self
    }

    fn strategy(&self, form: IvForm) -> Strategy<'_> {
        let close = unix_second(self.days.date(), time!(15:50));
        let rules = DayRules {
            document: &self.document,
            date: self.days.date(),
            dte: None,
            nearest: None,
            lot: None,
            lot_sizes: &[],
            risk_free_rates: &self.rates,
            prior_range: None,
            sessions: &self.sessions,
            session_end: close,
            session_close: time!(15:50),
            registry: &self.registry,
            in_run: None,
            special_session: false,
            session_open: unix_second(self.days.date(), time!(09:15)),
            expressions: Some(ExpressionDay {
                state: &self.state,
                sessions_per_year: Err(Unannualised::NoSessions),
            }),
            market_rows: &[],
            minute_rows: &[],
            entries_end: None,
        };
        Strategy::new(rules)
            .with_candle_frames()
            .with_candle_iv(form)
    }

    fn sim(&self) -> Sim<'_> {
        let context = Context {
            date: self.days.date(),
            exchange: Exchange::Nse,
            close_second: unix_second(self.days.date(), time!(15:50)),
            tables: Tables {
                charges: &[],
                plan: None,
            },
            model: Model::Ltp,
        };
        Sim::new(context, "NIFTY", 1, 1)
    }

    fn atm_iv(&self, form: IvForm) -> Vec<Option<f64>> {
        let strategy = self.strategy(form);
        let sim = self.sim();
        let mut view = View::new(Arc::clone(&self.days), &self.registry);
        let env = Env {
            parameters: Vec::new(),
            data_mode: Some(DataMode::Ohlc),
            underlying: Underlying::Index,
            leg_ids: Vec::new(),
        };
        let mut read = compile("atm_iv", &env).unwrap().evaluator();
        let previous = BTreeMap::new();
        let mut found = Vec::new();
        for second in self.seconds.iter().copied() {
            view.advance(second);
            let market = RunMarket {
                strategy: &strategy,
                view: &view,
                sim: &sim,
                now: moment(second),
                tracks: &[],
                previous: &previous,
                named_vix: &[],
            };
            found.push(match read.step(&market, second) {
                Value::Number(iv) => Some(iv),
                _ => None,
            });
        }
        found
    }

    fn rate_reports(&self, form: IvForm) -> usize {
        let mut strategy = self.strategy(form);
        let mut sim = self.sim();
        let mut view = View::new(Arc::clone(&self.days), &self.registry);
        strategy.open_expressions(&mut view);
        for second in self.seconds.iter().copied() {
            view.advance(second);
            strategy.step(&mut view, &mut sim, moment(second));
        }
        let events = strategy.events().iter();
        events
            .filter(|event| event.kind == "no_risk_free_rate")
            .count()
    }
}

fn moment(second: u64) -> Moment {
    Moment {
        second,
        realised: None,
        vix: None,
        vix_open: None,
    }
}

fn overlap_frames() -> Vec<Frame> {
    let spots = [
        2_420_000, 2_419_900, 2_420_150, 2_420_040, 2_420_500, 2_420_400, 2_424_600, 2_424_000,
    ];
    spots
        .iter()
        .enumerate()
        .map(|(at, spot)| Frame {
            second: OPEN_29 + 15 * (at as u64 + 1),
            spot: *spot,
            calls: vec![9_000; 5],
            puts: vec![1_000; 5],
        })
        .collect()
}

fn fyers_bench() -> Bench {
    let iv = CandleIv::of(&read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap());
    Bench::new("2026-10-29", &OVERLAP, &overlap_frames(), Some(iv))
}

fn reference_frames(seconds: &[u64]) -> Vec<Frame> {
    let all = reference();
    let cases = six_day_cases(&all);
    let close = |side: &str, strike: i64| {
        let case = cases
            .iter()
            .find(|c| c["side"] == side && (number(c, "strike") * 100.0) as i64 == strike)
            .unwrap();
        (number(case, "price") * 100.0).round() as i64
    };
    let frame = |second: u64| Frame {
        second,
        spot: 2_455_000,
        calls: REFERENCE
            .iter()
            .map(|strike| close("call", *strike))
            .collect(),
        puts: REFERENCE
            .iter()
            .map(|strike| close("put", *strike))
            .collect(),
    };
    seconds.iter().copied().map(frame).collect()
}

fn mean(call: f64, put: f64) -> Option<f64> {
    Some((call / 100.0 + put / 100.0) / 2.0)
}

#[test]
fn fyers_atm_iv_is_its_pair_s_iv_at_the_close_with_the_atm_from_the_spot_s_close() {
    let read = fyers_bench().atm_iv(IvForm::Fyers);
    let first = mean(12.5 + 0.5, 13.0 + 0.5);
    let second = mean(12.5 + 0.75 + 1.0 / 64.0, 13.0 + 0.75 - 1.0 / 64.0);
    let wanted = [None, None, None, first, None, None, None, second];
    assert_eq!(read, wanted);
}

#[test]
fn black76_atm_iv_is_worked_from_the_closes_at_a_close_frame_only() {
    let close = SIX_DAYS_MS / 1000;
    let bench = Bench::new(
        "2026-10-28",
        &REFERENCE,
        &reference_frames(&[close - 15, close]),
        None,
    )
    .rated();
    let read = bench.atm_iv(IvForm::Black76);
    assert_eq!(read[0], None);
    let at_close = read[1].unwrap();
    assert!((at_close - TWELVE).abs() < 5e-4, "{at_close}");
}

#[test]
fn black76_with_no_rate_in_force_is_unknown_and_said_once_a_day() {
    let close = SIX_DAYS_MS / 1000;
    let seconds = [close, close + 15, close + 30, close + 45, close + 60];
    let bench = Bench::new("2026-10-28", &REFERENCE, &reference_frames(&seconds), None);
    assert_eq!(bench.atm_iv(IvForm::Black76), [None; 5]);
    assert_eq!(bench.rate_reports(IvForm::Black76), 1);
    assert_eq!(fyers_bench().rate_reports(IvForm::Fyers), 0);
}
