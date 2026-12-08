use crate::archive::chain::columns::{Side, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::backtest::support::edited;
use crate::calendar::market::Unannualised;
use crate::candles::iv::IvForm;
use crate::clock::unix_second;
use crate::costs::charges::Tables;
use crate::costs::lots::Lot;
use crate::exchange::Exchange;
use crate::expr::{Market, MinuteSeries};
use crate::registry::key::{Index, Key};
use crate::registry::record::{KeyRecord, Record};
use crate::registry::table::Registry;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::run_market::RunMarket;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{Segment, SessionRow};
use crate::view::View;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use time::macros::{date, time};

const OPEN: u64 = 1_793_159_100;
const STRIKE: i64 = 2_500_000;
const PREMIUM: i64 = 10_000;
const BELOW: i64 = 2_490_000;
const ABOVE: i64 = 2_510_000;
const HIGHER: i64 = 2_530_000;

type Minute = [i64; 4];

fn frame(second: u64, spot: i64) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend((second * 1_000).to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend(spot.to_le_bytes());
    frame.extend(1_234i64.to_le_bytes());
    for side in 0..2 {
        for vector in 0..15 {
            frame.extend(1u64.to_le_bytes());
            let value: i64 = match vector {
                0 => PREMIUM,
                1 => 4_000,
                2 => 900,
                _ => 0,
            };
            frame.extend(value.to_le_bytes());
        }
        if side == 0 {
            frame.extend(1u64.to_le_bytes());
            frame.extend(STRIKE.to_le_bytes());
        }
    }
    frame
}

fn candle_day(minutes: &[Minute]) -> (tempfile::TempDir, Arc<DayColumns>, Vec<u64>) {
    let mut seconds = vec![OPEN];
    let mut frames = vec![frame(OPEN, BELOW)];
    for (minute, points) in minutes.iter().enumerate() {
        for (point, spot) in points.iter().enumerate() {
            let second = OPEN + 60 * minute as u64 + 15 * (point as u64 + 1);
            seconds.push(second);
            frames.push(frame(second, *spot));
        }
    }
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    let date = parse_date("2026-10-28").unwrap();
    let day = DayColumns::open(root.path(), named("NIFTY"), date, &WIRE_ORDER).unwrap();
    (root, Arc::new(day), seconds)
}

fn document(from: &str, entry: &str, exit: &str) -> Document {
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
enum Judged {
    Seconds,
    EveryFrame,
    Closes,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Decided {
    entries: Vec<u64>,
    exits: Vec<u64>,
}

struct Bench {
    _root: tempfile::TempDir,
    day: Arc<DayColumns>,
    seconds: Vec<u64>,
    registry: Registry,
    sessions: [SessionRow; 1],
    state: Mutex<Expressions>,
    document: Document,
}

impl Bench {
    fn new(document: Document, minutes: &[Minute]) -> Self {
        let (_root, day, seconds) = candle_day(minutes);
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
        let state = Mutex::new(Expressions::of(&document).unwrap().unwrap());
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

    fn strategy(&self, judged: Judged) -> Strategy<'_> {
        let rules = DayRules {
            document: &self.document,
            date: self.day.date(),
            dte: None,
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
            Judged::EveryFrame => strategy.with_candle_frames(),
            Judged::Closes => strategy.with_candle_frames().with_candle_iv(IvForm::Fyers),
        }
    }

    fn sim(&self) -> Sim<'_> {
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

    fn view(&self) -> View<'_> {
        View::new(Arc::clone(&self.day), &self.registry)
    }
}

fn moment(second: u64, realised: Option<i64>) -> Moment {
    Moment {
        second,
        realised,
        vix: None,
        vix_open: None,
    }
}

fn walk(document: Document, minutes: &[Minute], judged: Judged) -> Decided {
    let bench = Bench::new(document, minutes);
    let mut strategy = bench.strategy(judged);
    let (mut sim, mut view) = (bench.sim(), bench.view());
    strategy.open_expressions(&mut view);
    let mut decided = Decided::default();
    for second in bench.seconds.iter().copied() {
        view.advance(second);
        sim.fill_pending(&view, second);
        let mark = sim.mark(&view, second);
        let held = sim.position(0).is_some();
        strategy.step(&mut view, &mut sim, moment(second, mark.realised));
        if strategy.condition_day.entered_at == Some(second) {
            decided.entries.push(second);
        }
        if held && sim.has_pending(0) {
            decided.exits.push(second);
        }
    }
    decided
}

fn spike_minute(minutes: &[Minute], judged: Judged, second: u64) -> Option<f64> {
    let bench = Bench::new(document("09:15:00", "spot > 1", "spot > 99999"), minutes);
    let strategy = bench.strategy(judged);
    let (sim, mut view) = (bench.sim(), bench.view());
    view.advance(second);
    let previous = BTreeMap::new();
    let market = RunMarket {
        strategy: &strategy,
        view: &view,
        sim: &sim,
        now: moment(second, None),
        tracks: &[],
        previous: &previous,
        named_vix: &[],
    };
    market.minute(MinuteSeries::Spot, 0)
}

fn entries(from: &str, minutes: &[Minute], judged: Judged) -> Vec<u64> {
    walk(
        document(from, "spot > 25000", "spot > 99999"),
        minutes,
        judged,
    )
    .entries
}

#[test]
fn an_entry_true_only_at_an_open_or_an_extreme_frame_enters_there_unless_iv_is_known_at_closes_only()
 {
    let minutes = [[ABOVE, ABOVE, ABOVE, BELOW], [BELOW, BELOW, BELOW, ABOVE]];
    assert_eq!(
        entries("09:15:00", &minutes, Judged::EveryFrame),
        [OPEN + 15]
    );
    assert_eq!(entries("09:15:00", &minutes, Judged::Seconds), [OPEN + 15]);
    assert_eq!(entries("09:15:00", &minutes, Judged::Closes), [OPEN + 120]);
    let at_the_extreme = [[BELOW, ABOVE, BELOW, BELOW]];
    assert_eq!(
        entries("09:15:00", &at_the_extreme, Judged::EveryFrame),
        [OPEN + 30]
    );
    assert!(entries("09:15:00", &at_the_extreme, Judged::Closes).is_empty());
}

#[test]
fn an_entry_s_edge_is_measured_from_the_previous_frame_or_from_the_last_close() {
    let held_across = [
        [BELOW, BELOW, BELOW, ABOVE],
        [BELOW, BELOW, BELOW, ABOVE],
        [BELOW, BELOW, BELOW, BELOW],
        [BELOW, BELOW, BELOW, ABOVE],
    ];
    assert_eq!(
        entries("09:16:10", &held_across, Judged::EveryFrame),
        [OPEN + 120]
    );
    assert_eq!(
        entries("09:16:10", &held_across, Judged::Closes),
        [OPEN + 240]
    );
    let risen_since = [[BELOW, BELOW, BELOW, BELOW], [ABOVE, ABOVE, ABOVE, ABOVE]];
    assert_eq!(
        entries("09:16:10", &risen_since, Judged::EveryFrame),
        [OPEN + 75]
    );
    assert_eq!(
        entries("09:16:10", &risen_since, Judged::Closes),
        [OPEN + 120]
    );
}

#[test]
fn an_exit_condition_is_judged_at_every_frame() {
    let document = document("09:15:00", "spot > 25000", "spot > 25200");
    let minutes = [[BELOW, BELOW, BELOW, ABOVE], [ABOVE, HIGHER, ABOVE, ABOVE]];
    let decided = walk(document, &minutes, Judged::EveryFrame);
    assert_eq!(
        decided,
        Decided {
            entries: vec![OPEN + 60],
            exits: vec![OPEN + 90],
        }
    );
}

#[test]
fn spike_s_minute_for_today_on_candle_frames_is_the_close_frame_s_value() {
    let minutes = [[2_501_000, 2_499_000, 2_503_000, 2_502_000]];
    let frames = Judged::EveryFrame;
    assert_eq!(spike_minute(&minutes, frames, OPEN + 60), Some(2_502_000.0));
    assert_eq!(
        spike_minute(&minutes, Judged::Seconds, OPEN + 60),
        Some(2_503_000.0)
    );
    assert_eq!(spike_minute(&minutes, frames, OPEN + 45), None);
}
