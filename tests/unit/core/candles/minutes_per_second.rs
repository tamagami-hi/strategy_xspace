use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::support::candle_fixtures;
use crate::clock::sources::SourceDays;
use crate::clock::{Opens, unix_second};
use crate::registry::table::Registry;
use crate::view::bars::Timeframe;
use crate::view::series::PriceSeries;
use crate::view::{Holds, View};
use std::num::NonZeroU16;
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

const THURSDAY: Date = date!(2026 - 07 - 30);
const EXPIRY: Date = date!(2026 - 08 - 04);
const MILLIS: u64 = 1_000;
const SIDES: [Side; 2] = [Side::Call, Side::Put];
const COLUMNS: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];
const LOW: i64 = 2_490_000;
const HIGH: i64 = 2_510_000;

type Line = Vec<[Option<f64>; 4]>;

fn per_second(minutes: &CandleMinutes) -> Arc<DayColumns> {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: THURSDAY,
        expiry_date: EXPIRY,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axes = vec![minutes.strikes.as_slice(); minutes.closes.len()];
    let last_seconds = minutes.closes.iter().map(|close| (close - 1) * MILLIS);
    let rows = last_seconds
        .enumerate()
        .map(|(frame, ms)| (ms, frame as u32));
    let mut assembly = DayAssembly::new(identity, &COLUMNS, rows, &axes);
    assembly.allocate();
    let width = minutes.strikes.len();
    let mut ltps = vec![None; SIDES.len() * width];
    let mut volumes = vec![0; SIDES.len() * width];
    for frame in 0..minutes.closes.len() {
        assembly.set_spot(frame, minutes.spots[frame]);
        for position in 0..width {
            for (at, side) in SIDES.into_iter().enumerate() {
                let slot = at * width + position;
                let leg = minutes.traded(frame, side, position);
                if let Some(Traded {
                    close: Some(close),
                    volume,
                }) = leg
                {
                    ltps[slot] = Some(close);
                    volumes[slot] += volume.unwrap_or_default();
                }
                assembly.set_price(frame, side, PriceField::Ltp, position, ltps[slot]);
                assembly.set_quantity(frame, side, QuantityField::Volume, position, volumes[slot]);
            }
        }
    }
    Arc::new(assembly.finish())
}

fn lines<D: Holds>(days: D, ends: &[u64], strike: i64) -> Line {
    let ids = Registry::default();
    let mut view = View::new(days, &ids);
    let one = Timeframe::Minutes(NonZeroU16::MIN);
    let option = |side| PriceSeries::Option {
        side,
        strike_paise: strike,
    };
    view.track_straddle_vwap(StraddleOf::Atm);
    view.track_straddle_vwap(StraddleOf::Strike(strike));
    let call = view.track_bars(option(Side::Call), one, time!(15:30:00), 0);
    let put = view.track_bars(option(Side::Put), one, time!(15:30:00), 0);
    view.advance(*ends.last().unwrap());
    ends.iter()
        .flat_map(|end| [end - 1, *end])
        .map(|second| {
            [
                view.straddle_vwap_by(StraddleOf::Atm, second),
                view.straddle_vwap_by(StraddleOf::Strike(strike), second),
                view.vwap_by(call, second),
                view.vwap_by(put, second),
            ]
        })
        .collect()
}

fn known(line: &Line, of: usize) -> usize {
    line.iter().filter(|read| read[of].is_some()).count()
}

#[test]
fn a_candle_run_s_vwaps_on_the_run_fixture_equal_the_per_second_formula_over_its_minutes() {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let root = candle_fixtures().join("RUN");
    let source = PathSource::new(root, nifty, PathOrder::Adverse)
        .unwrap()
        .with_minutes(true);
    let minutes = CandleMinutes::of(&source.read(THURSDAY).unwrap());
    let ends = minutes.closes.clone();
    let candles = lines(Arc::new(source.open(THURSDAY).unwrap()), &ends, 2_500_000);
    let seconds = lines(per_second(&minutes), &ends, 2_500_000);
    assert_eq!(candles, seconds);
    assert_eq!(ends[0], unix_second(THURSDAY, time!(09:16:00)));
    assert_eq!(candles[1], [None; 4]);
    assert_eq!(
        candles[3],
        [Some(16_080.0), Some(16_080.0), Some(8_100.0), Some(7_980.0)]
    );
    assert_eq!(known(&candles, 0), 2 * 374 - 1);
}

fn cell(close: i64, volume: u64) -> Traded {
    Traded {
        close: Some(close),
        volume: Some(volume),
    }
}

const NONE: Traded = Traded {
    close: None,
    volume: None,
};

fn traded_by_minute() -> CandleMinutes {
    let low_calls = [cell(5_000, 10), cell(5_200, 30), cell(5_050, 20)];
    let low_puts = [cell(4_000, 15), cell(3_900, 25), cell(3_950, 10)];
    let high_calls = [cell(2_000, 1), cell(2_100, 2), cell(2_050, 3)];
    let high_puts = [NONE, NONE, cell(6_000, 4)];
    let later_low_calls = [cell(4_900, 5), NONE, cell(4_800, 40)];
    let later_low_puts = [cell(4_100, 50), cell(4_200, 5), cell(4_300, 10)];
    let later_high_calls = [cell(2_600, 60), cell(2_700, 30), cell(2_650, 20)];
    let later_high_puts = [cell(5_800, 70), cell(5_600, 35), cell(5_900, 25)];
    let calls = low_calls.into_iter().chain(later_low_calls);
    let puts = low_puts.into_iter().chain(later_low_puts);
    let highs = high_calls.into_iter().chain(later_high_calls);
    let high_puts = high_puts.into_iter().chain(later_high_puts);
    let open = unix_second(THURSDAY, time!(09:15:00));
    CandleMinutes {
        closes: (1..=6).map(|minute| open + 60 * minute).collect(),
        spots: [
            2_491_000, 2_492_000, 2_491_500, 2_509_000, 2_508_000, 2_509_500,
        ]
        .map(Some)
        .to_vec(),
        strikes: vec![LOW, HIGH],
        calls: calls
            .zip(highs)
            .flat_map(|(low, high)| [low, high])
            .collect(),
        puts: puts
            .zip(high_puts)
            .flat_map(|(low, high)| [low, high])
            .collect(),
    }
}

#[test]
fn a_straddle_and_its_legs_give_their_first_priced_minute_no_weight_as_per_second() {
    let minutes = traded_by_minute();
    let ends = minutes.closes.clone();
    let days = SourceDays::new(THURSDAY, None, Vec::new());
    let candles = lines(
        Arc::new(days.with_candle_minutes(minutes.clone())),
        &ends,
        HIGH,
    );
    let seconds = lines(per_second(&minutes), &ends, HIGH);
    assert_eq!(candles, seconds);
    let atm = (9_100.0 * 25.0 + 9_000.0 * 10.0) / 35.0;
    assert_eq!(candles[1][0], None);
    assert_eq!(candles[3][0], Some(9_100.0));
    assert_eq!(candles[5][0], Some(atm));
    assert_eq!(candles[3][2], Some(2_100.0));
    assert_eq!(candles[5][1..], [None, Some(10_350.0 / 5.0), None]);
    assert_eq!(
        candles[7][1..],
        [Some(8_400.0), Some(166_350.0 / 65.0), Some(5_800.0)]
    );
}
