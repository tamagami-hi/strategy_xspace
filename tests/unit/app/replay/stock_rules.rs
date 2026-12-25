use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Instrument};
use crate::replay::day::{Priced, ReplayDay};
use crate::replay::futures::{Asked as FuturesAsked, Futures, candle_tape, futures_of};
use crate::replay::manual::{Asked, BookAsked, Manual, ManualRows};
use crate::replay::stock::StockDay;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::MatrixKind;
use ssp_core::archive::matrix::assembly::{MatrixAssembly, MatrixIdentity};
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::archive::matrix::day::MatrixDay;
use ssp_core::archive::matrix::header::MAX_FUTURES;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::clock::sources::SourceDays;
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::results::fills::Side;
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use ssp_core::view::{Holds, View};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 24);
const OPEN: u64 = 1_793_245_500;

fn fixtures(under: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(under)
}

fn rows(futures: Futures, priced: Priced) -> ManualRows {
    ManualRows {
        underlying: "M&M".to_string(),
        kind: UnderlyingKind::Stock,
        date: DAY,
        exchange: Some(Exchange::Nse),
        sessions: Vec::new(),
        holidays: Vec::new(),
        lot_sizes: vec![LotSizeRow {
            id: 1,
            underlying: "M&M".to_string(),
            instrument_kind: InstrumentKind::StockFuture,
            lot_size: 200,
            first_expiry: date!(2026 - 10 - 01),
            verified: false,
        }],
        rates: Vec::new(),
        charges: Vec::new(),
        futures,
        pricing: OptionPricing::NoChain,
        priced,
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
    }
}

struct Walked {
    manual: Manual,
    view: View<Arc<SourceDays>>,
    frames: Vec<u64>,
}

impl Walked {
    fn at(&mut self, second: u64, asked: BookAsked) -> Value {
        self.view.advance(second);
        let Self {
            manual,
            view,
            frames,
        } = self;
        manual.serve((view, None), frames, second, asked).unwrap()
    }

    fn sold_with_a_stop(&mut self, second: u64, paise: i64) {
        let instrument = Instrument {
            expiry: EXPIRY,
            contract: Contract::Future,
        };
        self.at(
            second,
            BookAsked::Place(Asked {
                instrument,
                side: Side::Sell,
                lots: 1,
                second: None,
                key: None,
            }),
        );
        let stop = json!({ "type": "underlying", "value_paise": paise });
        let rules = json!({
            "risk": { "stop_loss": stop, "target": null, "check_on": { "type": "ltp" } },
            "reentry": null
        });
        let rules = Some(rules);
        self.at(
            second,
            BookAsked::Rules {
                leg: 1,
                rules,
                quotes: None,
            },
        );
    }

    fn exit(&mut self, second: u64) -> (u64, String) {
        let book = self.at(second, BookAsked::Read);
        let exit = &book["legs"][0]["exits"][0];
        let at = exit["ts"].as_u64().unwrap_or_default() / 1_000;
        (at, exit["reason"].as_str().unwrap_or("open").to_string())
    }
}

fn per_second() -> Walked {
    let archive = fixtures("examples/matrix-runs/regular/stock-only");
    let day = StockDay::open(&archive, None, "M&M", DAY).unwrap().unwrap();
    let view = View::new(day.days());
    let frames = day.seconds();
    let futures = futures_of(FuturesAsked {
        archive: &archive,
        store: None,
        kind: MatrixKind::Stocks,
        symbol: "M&M",
        date: DAY,
    });
    let priced = Priced::of_day(&ReplayDay::Stock(Arc::new(day)));
    Walked {
        manual: Manual::new(rows(futures, priced)),
        view,
        frames,
    }
}

fn on_candles() -> Walked {
    let ltp = [Column::Price(PriceField::Ltp)];
    let day =
        CandleReplayDay::open_stock(&fixtures("candles/SIDS"), "M&M", DAY, &ltp, None).unwrap();
    let day = Arc::new(day);
    let frames = (0..day.len()).map(|frame| day.second(frame)).collect();
    let futures = candle_tape(&day, MatrixKind::Stocks);
    Walked {
        manual: Manual::new(rows(futures, Priced::of_candles(&day))),
        view: View::new(day.days()),
        frames,
    }
}

#[test]
fn a_stock_s_future_stops_on_the_stock_s_price_whether_or_not_its_entry_second_was_captured() {
    for entry in [2, 3] {
        let mut walked = per_second();
        walked.sold_with_a_stop(OPEN + entry, 10);
        let exit = walked.exit(OPEN + 8);
        assert_eq!(exit, (OPEN + 5, "stop".to_string()), "{entry}");
    }
}

#[test]
fn a_stock_s_future_on_a_candle_day_stops_on_the_stock_s_own_candles() {
    for entry in [60, 90] {
        let mut walked = on_candles();
        walked.sold_with_a_stop(OPEN + entry, 100);
        let exit = walked.exit(OPEN + 180);
        assert_eq!(exit, (OPEN + 121, "stop".to_string()), "{entry}");
    }
}

#[derive(Debug)]
struct Hand(Vec<MatrixDay>);

impl Holds for Hand {
    fn date(&self) -> Date {
        DAY
    }

    fn chain(&self) -> Option<&DayColumns> {
        None
    }

    fn matrices(&self) -> &[MatrixDay] {
        &self.0
    }
}

#[test]
fn a_stock_s_price_before_its_first_trade_is_no_price_for_a_rule_as_for_a_run() {
    let identity = MatrixIdentity {
        kind: MatrixKind::Stocks,
        date: DAY,
        duplicates: 0,
        refused_frames: 0,
    };
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let stamps = [(OPEN * 1_000, 0), ((OPEN + 2) * 1_000, 0)];
    let names = ["M&M".to_string()];
    let listed = [Some([None; MAX_FUTURES])];
    let mut assembly = MatrixAssembly::new(identity, &names, &columns, stamps.into_iter(), &listed);
    assembly.allocate();
    for (frame, volume) in [(0, 0), (1, 900)] {
        assembly.set_price(frame, 0, Leg::Spot, PriceField::Ltp, Some(320_000));
        assembly.set_quantity(frame, 0, Leg::Spot, QuantityField::Volume, volume);
    }
    let mut view = View::new(Hand(vec![assembly.finish()]));
    view.advance(OPEN + 9);
    let priced = Priced::Stock { row: 0 };
    let seen = [0, 1, 2, 9].map(|after| priced.spot_at(&view, OPEN + after));
    assert_eq!(seen, [None, None, Some(320_000), Some(320_000)]);
}
