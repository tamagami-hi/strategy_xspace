use crate::archive::chain::columns::{Side, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::backtest::support::edited;
use crate::calendar::market::Unannualised;
use crate::candles::iv::IvForm;
use crate::candles::path_day::FrameGrid;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::costs::lots::Lot;
use crate::exchange::Exchange;
use crate::registry::key::{Index, Key};
use crate::registry::record::{KeyRecord, Record};
use crate::registry::table::Registry;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{Segment, SessionRow};
use crate::view::View;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use time::macros::{date, time};

pub(crate) const OPEN: u64 = 1_793_159_100;
const STRIKE: i64 = 2_500_000;
const AXIS: [i64; 3] = [2_400_000, STRIKE, 2_600_000];
pub(crate) const PREMIUM: i64 = 10_000;
pub(crate) const BELOW: i64 = 2_490_000;
pub(crate) const ABOVE: i64 = 2_510_000;
pub(crate) const HIGHER: i64 = 2_530_000;

pub(crate) type Minute = [i64; 4];
pub(crate) type Priced = [(i64, i64); 4];

pub(crate) fn spot_only(minutes: &[Minute]) -> Vec<Priced> {
    minutes
        .iter()
        .map(|minute| minute.map(|spot| (spot, PREMIUM)))
        .collect()
}

fn frame(second: u64, spot: i64, premium: i64, spread: i64) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend((second * 1_000).to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    let width = AXIS.len() as u64;
    for side in 0..2 {
        for vector in 0..15 {
            frame.extend(width.to_le_bytes());
            let value: i64 = match vector {
                0 => premium,
                1 => 4_000,
                2 => 900,
                5 if spread > 0 => premium - spread,
                7 if spread > 0 => premium + spread,
                _ => 0,
            };
            for _ in AXIS {
                frame.extend(value.to_le_bytes());
            }
        }
        if side == 0 {
            frame.extend(width.to_le_bytes());
            for strike in AXIS {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

fn candle_day(minutes: &[Priced], spread: i64) -> (tempfile::TempDir, Arc<DayColumns>, Vec<u64>) {
    let mut seconds = vec![OPEN];
    let mut frames = vec![frame(OPEN, BELOW, PREMIUM, spread)];
    for (minute, points) in minutes.iter().enumerate() {
        for (point, (spot, premium)) in points.iter().enumerate() {
            let second = OPEN + 60 * minute as u64 + 15 * (point as u64 + 1);
            seconds.push(second);
            frames.push(frame(second, *spot, *premium, spread));
        }
    }
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    let date = parse_date("2026-10-28").unwrap();
    let day = DayColumns::open(root.path(), named("NIFTY"), date, &WIRE_ORDER).unwrap();
    (root, Arc::new(day), seconds)
}

pub(crate) fn document(from: &str, entry: &str, exit: &str) -> Document {
    edited(|doc: &mut Value| {
        for leg in 0..2 {
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["reentry"] = Value::Null;
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        doc["timing"]["entry"] = json!({ "between": [from, "15:00:00"] });
        doc["entry"] = json!({ "type": "condition", "expr": entry, "max_entries": 1 });
        doc["exit_conditions"] = json!([{ "expr": exit, "exit": "all" }]);
    })
}

fn registered() -> Registry {
    let mut registry = Registry::default();
    for (id, side) in [(1, Side::Call), (2, Side::Put)] {
        let key = Key::IndexOption {
            index: Index::classified(named("NIFTY")).unwrap(),
            expiry: date!(2026 - 11 - 03),
            strike_paise: STRIKE,
            side,
        };
        registry.apply(&Record::Key(KeyRecord { id, key })).unwrap();
    }
    registry
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Judged {
    Seconds,
    EveryFrame,
    Closes,
}

pub(crate) struct Bench {
    _root: tempfile::TempDir,
    day: Arc<DayColumns>,
    pub(crate) seconds: Vec<u64>,
    registry: Registry,
    sessions: [SessionRow; 1],
    state: Mutex<Expressions>,
    document: Document,
}

impl Bench {
    pub(crate) fn new(document: Document, minutes: &[Priced]) -> Self {
        Self::quoted(document, minutes, 0)
    }

    pub(crate) fn quoted(document: Document, minutes: &[Priced], spread: i64) -> Self {
        let (_root, day, seconds) = candle_day(minutes, spread);
        let sessions = [SessionRow {
            id: 1,
            exchange: Exchange::Nse,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:30),
            expiring_index_close: None,
            effective_from: date!(2024 - 10 - 01),
            verified: false,
            on_date: None,
        }];
        let state = Mutex::new(Expressions::of(&document).unwrap().unwrap_or_default());
        Self {
            _root,
            day,
            seconds,
            registry: registered(),
            sessions,
            state,
            document,
        }
    }

    fn close(&self) -> u64 {
        unix_second(self.day.date(), time!(15:30))
    }

    pub(crate) fn strategy(&self, judged: Judged) -> Strategy<'_> {
        let rules = DayRules {
            document: &self.document,
            date: self.day.date(),
            dte: None,
            session_dte: None,
            nearest: None,
            lot: Some(Lot {
                size: 65,
                verified: false,
                row: 1,
            }),
            lot_sizes: &[],
            risk_free_rates: &[],
            prior_range: None,
            sessions: &self.sessions,
            holidays: &[],
            exchange: crate::exchange::Exchange::Nse,
            session_end: self.close(),
            session_close: time!(15:30),
            registry: &self.registry,
            in_run: None,
            special_session: false,
            session_open: OPEN,
            expressions: Some(ExpressionDay {
                state: &self.state,
                sessions_per_year: Err(Unannualised::NoSessions),
            }),
            market_rows: &[],
            minute_rows: &[],
            entries_end: None,
        };
        let strategy = Strategy::new(rules);
        match judged {
            Judged::Seconds => strategy,
            Judged::EveryFrame => strategy.with_candle_frames(FrameGrid::MINUTE),
            Judged::Closes => strategy
                .with_candle_frames(FrameGrid::MINUTE)
                .with_candle_iv(IvForm::Fyers),
        }
    }

    pub(crate) fn sim(&self) -> Sim<'_> {
        let context = Context {
            date: self.day.date(),
            exchange: Exchange::Nse,
            close_second: self.close(),
            tables: Tables {
                charges: &[],
                plan: None,
            },
            model: Model::Ltp,
        };
        Sim::new(context, "NIFTY", 1, 1)
    }

    pub(crate) fn candle_sim(&self) -> Sim<'_> {
        let context = Context {
            date: self.day.date(),
            exchange: Exchange::Nse,
            close_second: self.close(),
            tables: Tables {
                charges: &[],
                plan: None,
            },
            model: Model::Candle { slippage_paise: 0 },
        };
        Sim::new(context, "NIFTY", 1, 1)
    }

    pub(crate) fn view(&self) -> View<'_> {
        View::new(Arc::clone(&self.day), &self.registry)
    }
}

pub(crate) fn moment(second: u64, realised: Option<i64>) -> Moment {
    Moment {
        second,
        realised,
        vix: None,
        vix_open: None,
        vix_second: None,
    }
}

impl Bench {
    pub(crate) fn touch_sim(&self, delay_seconds: u64) -> Sim<'_> {
        let context = Context {
            date: self.day.date(),
            exchange: Exchange::Nse,
            close_second: self.close(),
            tables: Tables {
                charges: &[],
                plan: None,
            },
            model: Model::Touch { delay_seconds },
        };
        Sim::new(context, "NIFTY", 1, 1)
    }
}
