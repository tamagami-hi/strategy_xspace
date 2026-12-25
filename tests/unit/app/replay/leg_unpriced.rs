use crate::replay::alert_market::OptionPricing;
use crate::replay::book::{Contract, Instrument};
use crate::replay::day::Priced;
use crate::replay::futures::{Futures, NoFutures};
use crate::replay::manual::{Asked, BookAsked, Manual, ManualRows};
use serde_json::{Value, json};
use ssp_core::archive::chain::assembly::{ChainIdentity, DayAssembly};
use ssp_core::archive::chain::columns::{Column, PriceField, Side as ChainSide};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::clock::unix_second;
use ssp_core::exchange::{Exchange, UnderlyingKind};
use ssp_core::results::fills::Side;
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use ssp_core::view::{Holds, View};
use std::path::Path;
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 03);
const STRIKE: i64 = 2_500_000;
const SPOT: i64 = 2_500_000;
const RISEN: i64 = SPOT + 6_000;
const SECOND_MS: u64 = 1_000;

fn rows(pricing: OptionPricing, priced: Priced) -> ManualRows {
    ManualRows {
        underlying: "NIFTY".to_string(),
        kind: UnderlyingKind::Index,
        date: DAY,
        exchange: Some(Exchange::Nse),
        sessions: Vec::new(),
        holidays: Vec::new(),
        lot_sizes: vec![LotSizeRow {
            id: 1,
            underlying: "NIFTY".to_string(),
            instrument_kind: InstrumentKind::IndexOption,
            lot_size: 65,
            first_expiry: date!(2026 - 10 - 01),
            verified: false,
        }],
        rates: Vec::new(),
        charges: Vec::new(),
        futures: Futures::Missing(NoFutures::NoFile {
            folder: "INDICES_FnO",
            date: DAY,
        }),
        pricing,
        priced,
        stand_ins: Vec::new(),
        no_lot: Vec::new(),
    }
}

struct Walked<D> {
    manual: Manual,
    view: View<D>,
    frames: Vec<u64>,
}

impl<D: Holds> Walked<D> {
    fn at(&mut self, second: u64, asked: BookAsked) -> Value {
        self.view.advance(second);
        let viewed = (&self.view, None);
        self.manual
            .serve(viewed, &self.frames, second, asked)
            .unwrap()
    }

    fn sold_with_a_stop(&mut self, second: u64, instrument: Instrument, paise: i64) {
        let sale = Asked {
            instrument,
            side: Side::Sell,
            lots: 1,
            second: None,
            key: None,
        };
        self.at(second, BookAsked::Place(sale));
        let stop = json!({ "type": "underlying", "value_paise": paise });
        let rules = json!({
            "risk": { "stop_loss": stop, "target": null, "check_on": { "type": "ltp" } },
            "reentry": null
        });
        let asked = BookAsked::Rules {
            leg: 1,
            rules: Some(rules),
            quotes: None,
        };
        self.at(second, asked);
    }
}

fn call(strike_paise: i64, expiry: Date) -> Instrument {
    Instrument {
        expiry,
        contract: Contract::Option {
            side: ChainSide::Call,
            strike_paise,
        },
    }
}

fn open() -> u64 {
    unix_second(DAY, time!(09:15))
}

fn quoted(frames: &[(i64, Option<i64>)]) -> DayColumns {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: DAY,
        expiry_date: EXPIRY,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let (held, gone) = ([STRIKE - 5_000, STRIKE], [STRIKE - 5_000]);
    let axes: [&[i64]; 2] = [&held, &gone];
    let stamps = frames.iter().enumerate();
    let stamps =
        stamps.map(|(at, (_, ltp))| ((open() + at as u64) * SECOND_MS, u32::from(ltp.is_none())));
    let stamps: Vec<(u64, u32)> = stamps.collect();
    let columns = [Column::Price(PriceField::Ltp)];
    let mut assembly = DayAssembly::new(identity, &columns, stamps.into_iter(), &axes);
    assembly.allocate();
    for (at, (spot, ltp)) in frames.iter().enumerate() {
        assembly.set_spot(at, Some(*spot));
        assembly.set_price(at, ChainSide::Call, PriceField::Ltp, 0, Some(20_000));
        if ltp.is_some() {
            assembly.set_price(at, ChainSide::Call, PriceField::Ltp, 1, *ltp);
        }
    }
    assembly.finish()
}

#[test]
fn a_strike_off_the_frame_s_axis_is_judged_on_the_spot_and_leaves_at_its_next_price() {
    let priced = (SPOT, Some(10_000));
    let back = (SPOT, Some(10_400));
    let day = quoted(&[priced, priced, (RISEN, None), (SPOT, None), back, back]);
    let frames = (0..day.len()).map(|frame| day.second(frame)).collect();
    let mut walked = Walked {
        manual: Manual::new(rows(OptionPricing::Chain, Priced::Chain)),
        view: View::new(Arc::new(day)),
        frames,
    };
    walked.sold_with_a_stop(open(), call(STRIKE, EXPIRY), 5_000);
    let waiting = walked.at(open() + 3, BookAsked::Read);
    let said = json!({
        "ts": (open() + 2) * SECOND_MS,
        "kind": "exit_awaits_price",
        "leg": 1,
        "reason": "stop",
        "spot_paise": RISEN,
    });
    assert_eq!(waiting["legs"][0]["rules"]["events"], json!([said]));
    assert_eq!(waiting["legs"][0]["exits"], json!([]));
    let left = walked.at(open() + 5, BookAsked::Read);
    let exit = &left["legs"][0]["exits"][0];
    assert_eq!(exit["ts"], json!((open() + 4) * SECOND_MS));
    assert_eq!(
        (&exit["reason"], &exit["price_paise"]),
        (&json!("stop"), &json!(10_400))
    );
}

struct Missing {
    position: usize,
    entry: usize,
    reached: usize,
    back: usize,
    stop: i64,
}

fn missing_minute(day: &CandleReplayDay) -> Option<Missing> {
    let close = |frame: usize, position: usize| {
        let cell = day.leg(frame, ChainSide::Call, position);
        cell.and_then(|cell| cell.close())
    };
    let of = |position: usize, entry: usize| {
        let spot = day.spot(entry).close()?;
        close(entry, position)?;
        let reached = entry + 1;
        let stop = day.spot(reached).high()? - spot;
        let gone = close(reached, position).is_none() && stop > 0;
        let back = (reached..day.len()).find(|frame| close(*frame, position).is_some())?;
        gone.then_some(Missing {
            position,
            entry,
            reached,
            back,
            stop,
        })
    };
    let strikes = 0..day.strikes().len();
    strikes
        .flat_map(|position| (0..day.len() - 1).map(move |entry| (position, entry)))
        .find_map(|(position, entry)| of(position, entry))
}

#[test]
fn a_minute_without_the_option_s_candle_is_judged_on_the_spot_s_candle() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    let ltp = [Column::Price(PriceField::Ltp)];
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = CandleReplayDay::open_index(&root, nifty, DAY, &ltp).unwrap();
    let found = missing_minute(&day).expect("a minute the option did not trade in");
    let day = Arc::new(day);
    let instrument = call(day.strikes()[found.position], day.expiry().unwrap());
    let priced = Priced::of_candles(&day);
    let mut walked = Walked {
        manual: Manual::new(rows(OptionPricing::Candles(Arc::clone(&day)), priced)),
        view: View::new(day.days()),
        frames: day.seconds(),
    };
    walked.sold_with_a_stop(day.second(found.entry), instrument, found.stop);
    let left = walked.at(day.second(found.back) + 1, BookAsked::Read);
    let leg = &left["legs"][0];
    let said = &leg["rules"]["events"][0];
    let reached = json!(day.second(found.reached) * SECOND_MS);
    assert_eq!(
        (&said["kind"], &said["ts"]),
        (&json!("exit_awaits_price"), &reached)
    );
    assert_eq!(leg["readings"]["stop"]["acted_ts"], reached);
    let back = day.leg(found.back, ChainSide::Call, found.position);
    let exit = &leg["exits"][0];
    assert_eq!(exit["ts"], json!(day.second(found.back) * SECOND_MS));
    assert_eq!(exit["price_paise"], json!(back.unwrap().close()));
}
