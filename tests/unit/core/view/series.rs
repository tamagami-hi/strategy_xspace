use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::archive::support::{Cell, cell_frame, fixtures, ltp_day};
use crate::clock::Opens;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};
use crate::registry::support::three_roots;
use crate::registry::table::Registry;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::macros::{date, time};

const FIRST: u64 = 1_793_245_500;

fn minute() -> Timeframe {
    Timeframe::Minutes(NonZeroU16::new(1).unwrap())
}

fn chain(date: Date) -> Arc<DayColumns> {
    Arc::new(
        DayColumns::open(
            &fixtures().join("archive"),
            Underlying::from_name("NIFTY").unwrap(),
            date,
            &WIRE_ORDER,
        )
        .unwrap(),
    )
}

#[test]
fn a_tracked_bar_is_visible_only_once_its_window_ends_and_rewinds_with_the_view() {
    let ids = Registry::default();
    let mut view = View::new(chain(date!(2026 - 10 - 29)), &ids);
    let track = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    assert!(view.bars(track).is_none());
    for now in FIRST..FIRST + 60 {
        view.advance(now);
        assert!(view.bars(track).is_none(), "{now}");
        assert_eq!(view.bar_shortage(track), Some(1));
    }
    view.advance(FIRST + 60);
    assert_eq!(
        view.bars(track).map(|bars| bars
            .iter()
            .map(|b| (
                b.start, b.end, b.open, b.high, b.low, b.close, b.volume, b.gapped, b.partial,
            ))
            .collect::<Vec<_>>()),
        Some(vec![(
            FIRST,
            FIRST + 60,
            2_456_707,
            2_456_708,
            2_456_707,
            2_456_708,
            None,
            58,
            false
        )])
    );
    assert_eq!(view.bar_shortage(track), Some(0));
    view.advance(FIRST + 59);
    assert!(view.bars(track).is_none());
    assert!(view.bars(track + 1).is_none());
}

#[test]
fn option_samples_use_each_visible_frames_own_strike_axis_and_volume() {
    let ids = Registry::default();
    let mut view = View::new(chain(date!(2026 - 10 - 29)), &ids);
    let option = PriceSeries::Option {
        side: Side::Call,
        strike_paise: 2_420_000,
    };
    view.advance(FIRST + 1);
    assert_eq!(
        option.samples(&view),
        [
            Sample {
                second: FIRST,
                ltp: Some(2_420_100),
                volume: Some(2_010_140)
            },
            Sample {
                second: FIRST + 1,
                ltp: Some(2_420_200),
                volume: Some(2_020_140)
            },
        ]
    );
    let mut shifted = View::new(chain(date!(2026 - 09 - 01)), &ids);
    shifted.advance(1_788_234_310);
    let absent = PriceSeries::Option {
        side: Side::Call,
        strike_paise: 2_450_000,
    };
    assert_eq!(
        absent.samples(&shifted).last().copied(),
        Some(Sample {
            second: 1_788_234_310,
            ltp: None,
            volume: None,
        })
    );
    assert!(
        absent
            .samples(&shifted)
            .iter()
            .all(|s| s.second <= 1_788_234_310)
    );
}

#[test]
fn matrix_series_keep_their_own_sampling_clock_and_unknown_rows() {
    let root = three_roots();
    let matrix = |kind, symbols: &[&str]| MatrixSource {
        kind,
        symbols: symbols.iter().map(|s| s.to_string()).collect(),
        columns: WIRE_ORDER.to_vec(),
    };
    let sources = Sources {
        archive: root.path().to_path_buf(),
        chain: Some(ChainSource {
            underlying: Underlying::from_name("NIFTY").unwrap(),
            columns: WIRE_ORDER.to_vec(),
        }),
        matrices: vec![
            matrix(MatrixKind::IndexFno, &["NIFTY"]),
            matrix(MatrixKind::Stocks, &["M&M", "ABB", "NOSUCH"]),
        ],
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let ids = Registry::default();
    let mut view = View::new(Arc::new(sources.open(date!(2026 - 10 - 29)).unwrap()), &ids);
    view.advance(FIRST + 6);
    let fno = PriceSeries::Matrix {
        kind: MatrixKind::IndexFno,
        symbol: "NIFTY".into(),
        leg: Leg::Spot,
    };
    let mm = PriceSeries::Matrix {
        kind: MatrixKind::Stocks,
        symbol: "M&M".into(),
        leg: Leg::FutCurrent,
    };
    assert_eq!(
        fno.samples(&view)
            .iter()
            .map(|s| s.second)
            .collect::<Vec<_>>(),
        [FIRST, FIRST + 1, FIRST + 2]
    );
    assert!(fno.samples(&view).iter().all(|s| s.volume.is_none()));
    assert_eq!(
        mm.samples(&view)
            .iter()
            .map(|s| s.second)
            .collect::<Vec<_>>(),
        (FIRST..=FIRST + 6).collect::<Vec<_>>()
    );
    assert_eq!(mm.samples(&view)[1].volume, Some(0));
    let abb = PriceSeries::Matrix {
        kind: MatrixKind::Stocks,
        symbol: "ABB".into(),
        leg: Leg::Spot,
    };
    let samples = abb.samples(&view);
    assert_eq!(
        samples.iter().map(|s| s.ltp.is_some()).collect::<Vec<_>>(),
        [false, false, true, true, true, false, false]
    );
    let missing = PriceSeries::Matrix {
        kind: MatrixKind::Stocks,
        symbol: "NOSUCH".into(),
        leg: Leg::Spot,
    };
    assert_eq!(missing.samples(&view).len(), 7);
    assert!(
        missing
            .samples(&view)
            .iter()
            .all(|s| s.ltp.is_none() && s.volume.is_none())
    );
}

#[test]
fn a_matrix_future_series_resolves_its_expiry_in_each_frame() {
    let root = three_roots();
    let sources = Sources {
        archive: root.path().to_path_buf(),
        chain: None,
        matrices: vec![MatrixSource {
            kind: MatrixKind::IndexFno,
            symbols: vec!["NIFTY".into()],
            columns: WIRE_ORDER.to_vec(),
        }],
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let ids = Registry::default();
    let mut view = View::new(Arc::new(sources.open(date!(2026 - 10 - 29)).unwrap()), &ids);
    view.advance(FIRST + 1);
    let future = PriceSeries::MatrixFuture {
        kind: MatrixKind::IndexFno,
        symbol: "NIFTY".into(),
        expiry: date!(2026 - 12 - 29),
    };
    assert_eq!(
        future
            .samples(&view)
            .iter()
            .map(|s| s.ltp)
            .collect::<Vec<_>>(),
        [Some(120_101_000), Some(120_102_000)]
    );
    let absent = PriceSeries::MatrixFuture {
        kind: MatrixKind::IndexFno,
        symbol: "NIFTY".into(),
        expiry: date!(2027 - 02 - 23),
    };
    assert_eq!(
        absent
            .samples(&view)
            .iter()
            .map(|s| s.ltp)
            .collect::<Vec<_>>(),
        [None, None]
    );
}

#[test]
fn an_untraded_option_s_sample_has_no_ltp_since_it_is_yesterday_s_close() {
    let open = crate::clock::unix_second(date!(2026 - 10 - 28), time!(09:15));
    let at = |seconds: u64| (open + seconds) * 1_000;
    let call = |ltp, volume| Cell {
        ltp,
        oi: 1_000,
        volume,
        bid: ltp - 10,
        ask: ltp + 10,
    };
    let row = |ltp, volume| [(2_500_000, call(ltp, volume), call(9_000, 40))];
    let (_root, day) = ltp_day(&[
        cell_frame(at(0), 2_500_100, &row(5_000, 0)),
        cell_frame(at(1), 2_500_100, &row(10_000, 12)),
    ]);
    let ids = Registry::default();
    let mut view = View::new(day, &ids);
    view.advance(open + 1);
    let option = |side| PriceSeries::Option {
        side,
        strike_paise: 2_500_000,
    };
    let read = |side| {
        option(side)
            .samples(&view)
            .iter()
            .map(|s| (s.ltp, s.volume))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        read(Side::Call),
        [(None, Some(0)), (Some(10_000), Some(12))]
    );
    assert_eq!(
        read(Side::Put),
        [(Some(9_000), Some(40)), (Some(9_000), Some(40))]
    );
}

#[test]
fn an_untraded_future_s_sample_has_no_ltp_since_it_is_yesterday_s_close() {
    let root = three_roots();
    let sources = Sources {
        archive: root.path().to_path_buf(),
        chain: None,
        matrices: vec![MatrixSource {
            kind: MatrixKind::Stocks,
            symbols: vec!["M&M".into()],
            columns: WIRE_ORDER.to_vec(),
        }],
        day_budget_bytes: 160 * 1024 * 1024,
    };
    let ids = Registry::default();
    let mut view = View::new(Arc::new(sources.open(date!(2026 - 10 - 29)).unwrap()), &ids);
    view.advance(FIRST + 3);
    let future = PriceSeries::Matrix {
        kind: MatrixKind::Stocks,
        symbol: "M&M".into(),
        leg: Leg::FutCurrent,
    };
    let samples = future.samples(&view);
    assert_eq!(samples[1].volume, Some(0));
    assert_eq!(samples[1].ltp, None);
}
