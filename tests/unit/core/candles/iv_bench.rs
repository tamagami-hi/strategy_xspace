use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::backtest::support::edited;
use crate::calendar::market::Unannualised;
use crate::candles::iv::{CandleIv, IvForm, atm_iv};
use crate::candles::path_day::FrameGrid;
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::exchange::Exchange;
use crate::expr::{DataMode, Env, Underlying, Value, compile};
use crate::greeks::priced::{number, reference};
use crate::greeks::pricings;
use crate::market_table::minutes::Pricing;
use crate::results::events::Event;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::run_market::RunMarket;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::view::View;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use time::macros::{date, time};

pub(super) const REFERENCE: [i64; 3] = [2_425_000, 2_455_000, 2_485_000];

pub(super) struct Frame {
    pub(super) second: u64,
    pub(super) spot: i64,
    pub(super) calls: Vec<i64>,
    pub(super) puts: Vec<i64>,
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

fn six_days_at(all: &[Json], sigma: f64) -> Vec<&Json> {
    all.iter()
        .filter(|c| {
            number(c, "forward") == 24_567.06
                && number(c, "years") == 6.0 / 365.0
                && number(c, "rate") == 0.055
                && number(c, "sigma") == sigma
        })
        .collect()
}

pub(super) fn priced(second: u64, spot: i64, sigmas: [f64; 3]) -> Frame {
    let all = reference();
    let close = |side: &str, at: usize| {
        let cases = six_days_at(&all, sigmas[at]);
        let case = cases
            .iter()
            .find(|c| c["side"] == side && (number(c, "strike") * 100.0) as i64 == REFERENCE[at])
            .unwrap();
        (number(case, "price") * 100.0).round() as i64
    };
    Frame {
        second,
        spot,
        calls: (0..REFERENCE.len()).map(|at| close("call", at)).collect(),
        puts: (0..REFERENCE.len()).map(|at| close("put", at)).collect(),
    }
}

pub(super) struct Bench {
    _root: tempfile::TempDir,
    days: Arc<SourceDays>,
    seconds: Vec<u64>,
    sessions: Vec<SessionRow>,
    rates: Vec<RiskFreeRateRow>,
    state: Mutex<Expressions>,
    document: Document,
}

impl Bench {
    pub(super) fn new(date: &str, strikes: &[i64], frames: &[Frame], iv: Option<CandleIv>) -> Self {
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

    pub(super) fn rated(mut self) -> Self {
        self.rates = vec![RiskFreeRateRow {
            id: 7,
            effective_from: date!(2026 - 06 - 06),
            rate_ppb: 55_000_000,
        }];
        self
    }

    pub(super) fn entering_late_on(mut self, condition: &str) -> Self {
        self.document = edited(|doc| {
            doc["timing"]["entry"] = json!({ "between": ["09:15:00", "15:45:00"] });
            doc["timing"]["exit_time"] = json!("15:48:00");
            doc["timing"]["no_reentry_after"] = json!("15:45:00");
            doc["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
        });
        self.state = Mutex::new(Expressions::of(&self.document).unwrap().unwrap());
        self
    }

    fn strategy(&self, form: IvForm) -> Strategy<'_> {
        let close = unix_second(self.days.date(), time!(15:50));
        let rules = DayRules {
            document: &self.document,
            date: self.days.date(),
            dte: None,
            session_dte: None,
            nearest: None,
            lot: None,
            lot_sizes: &[],
            risk_free_rates: &self.rates,
            prior_range: None,
            sessions: &self.sessions,
            holidays: &[],
            exchange: crate::exchange::Exchange::Nse,
            session_end: close,
            session_close: time!(15:50),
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
            .with_candle_frames(FrameGrid::MINUTE)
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

    pub(super) fn read(&self, text: &str, form: IvForm) -> Vec<Option<f64>> {
        let strategy = self.strategy(form);
        let sim = self.sim();
        let mut view = View::new(Arc::clone(&self.days));
        let env = Env {
            parameters: Vec::new(),
            data_mode: Some(DataMode::Ohlc),
            candle_seconds: 60,
            underlying: Underlying::Index,
            leg_ids: Vec::new(),
        };
        let mut read = compile(text, &env).unwrap().evaluator();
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

    pub(super) fn atm_iv_pricings(&self, form: IvForm) -> (Option<f64>, u32) {
        let mut view = View::new(Arc::clone(&self.days));
        view.advance(*self.seconds.last().unwrap());
        let chain = view.latest().unwrap();
        let pricing = Pricing {
            rates: &self.rates,
            sessions: &self.sessions,
        };
        pricings::take();
        let iv = atm_iv(&chain, form, None, pricing);
        (iv, pricings::take())
    }

    pub(super) fn atm_iv(&self, form: IvForm) -> Vec<Option<f64>> {
        self.read("atm_iv", form)
    }

    pub(super) fn event_seconds(&self, form: IvForm, kind: &str) -> Vec<i64> {
        let mut strategy = self.strategy(form);
        let mut sim = self.sim();
        let mut view = View::new(Arc::clone(&self.days));
        strategy.open_expressions(&mut view);
        for second in self.seconds.iter().copied() {
            view.advance(second);
            strategy.step(&mut view, &mut sim, moment(second));
        }
        let events = strategy.events().iter();
        events
            .filter(|event| event.kind == kind)
            .map(|event| event.ts / 1_000)
            .collect()
    }

    pub(super) fn ended_events(&self, form: IvForm) -> Vec<Event> {
        let mut strategy = self.strategy(form);
        let mut sim = self.sim();
        let mut view = View::new(Arc::clone(&self.days));
        strategy.open_expressions(&mut view);
        for second in self.seconds.iter().copied() {
            view.advance(second);
            strategy.step(&mut view, &mut sim, moment(second));
        }
        let last = self.seconds.last().copied().unwrap_or_default();
        strategy
            .end_session(&mut view, &mut sim, moment(last))
            .events
    }

    pub(super) fn rate_reports(&self, form: IvForm) -> usize {
        self.event_seconds(form, "no_risk_free_rate").len()
    }
}

fn moment(second: u64) -> Moment {
    Moment {
        second,
        realised: None,
        vix: None,
        vix_open: None,
        vix_second: None,
    }
}
