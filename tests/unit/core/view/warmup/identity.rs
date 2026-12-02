use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::archive::support::named;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};

const PRIOR: Date = date!(2026 - 09 - 01);
const OLDER: Date = date!(2026 - 08 - 31);

fn chain_source(name: &str) -> DaySource {
    DaySource {
        underlying: named(name),
        ..source(&fixtures().join("archive")).source
    }
}

fn sources(name: Option<&str>, root: &std::path::Path, matrices: Vec<MatrixSource>) -> Sources {
    Sources {
        archive: root.to_path_buf(),
        chain: name.map(|name| ChainSource {
            underlying: named(name),
            columns: WIRE_ORDER.to_vec(),
        }),
        matrices,
        day_budget_bytes: 160 * 1024 * 1024,
    }
}

fn option(strike_paise: i64) -> PriceSeries {
    PriceSeries::Option {
        side: Side::Call,
        strike_paise,
    }
}

#[test]
fn nifty_chain_spot_cannot_be_warmed_by_the_standard_banknifty_source() {
    let ids = Registry::default();
    let mut view = View::new(Arc::new(chain_source("NIFTY").open(FIRST).unwrap()), &ids);
    let track = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let report = warm_up(&chain_source("BANKNIFTY"), [PRIOR], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(report.shortages(), [(track, 1)]);
    assert_eq!(report.refused(), [(PRIOR,
        "mismatched chain for ChainSpot: expected INDICES/NIFTY, source opened INDICES/BANKNIFTY".to_string())]);
    assert_eq!(report.read_days(), [PRIOR]);
    assert_eq!(view.now(), None);
    view.advance(unix_second(FIRST, time!(09:15)));
    assert!(view.bars(track).is_none());
    assert_eq!(view.latest().unwrap().underlying(), named("NIFTY"));
}

#[test]
fn a_nifty_straddle_cannot_be_warmed_by_the_standard_banknifty_source() {
    use crate::view::straddle::StraddlePick;
    let ids = Registry::default();
    let mut view = View::new(Arc::new(chain_source("NIFTY").open(FIRST).unwrap()), &ids);
    let straddle = PriceSeries::Straddle(StraddlePick::Atm(0));
    let track = view.track_bars(straddle, minute(), time!(15:40), 1);
    let report = warm_up(&chain_source("BANKNIFTY"), [PRIOR], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(report.shortages(), [(track, 1)]);
    assert_eq!(report.refused(), [(PRIOR,
        "mismatched chain for Straddle(Atm(0)): expected INDICES/NIFTY, source opened INDICES/BANKNIFTY".to_string())]);
}

#[test]
fn nifty_options_cannot_be_warmed_by_the_standard_banknifty_source() {
    let ids = Registry::default();
    let mut view = View::new(Arc::new(chain_source("NIFTY").open(FIRST).unwrap()), &ids);
    let track = view.track_bars(option(5_470_000), minute(), time!(15:40), 1);
    let report = warm_up(&chain_source("BANKNIFTY"), [PRIOR], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(report.shortages(), [(track, 1)]);
    assert_eq!(report.refused(), [(PRIOR,
        "mismatched chain for Option { side: Call, strike_paise: 5470000 }: expected INDICES/NIFTY, source opened INDICES/BANKNIFTY".to_string())]);
    view.advance(unix_second(FIRST, time!(09:15)));
    assert!(view.bars(track).is_none());
}

#[test]
fn a_prior_day_without_the_active_chain_is_named_per_relative_track() {
    let root = fixtures().join("archive");
    let active = sources(Some("NIFTY"), &root, Vec::new());
    let prior = sources(None, &root, Vec::new());
    let ids = Registry::default();
    let mut view = View::new(Arc::new(active.open(FIRST).unwrap()), &ids);
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let option = view.track_bars(option(2_460_000), minute(), time!(15:40), 1);
    let report = warm_up(&prior, [PRIOR], &mut view, |_, _| Some(time!(15:40)));
    assert_eq!(report.shortages(), [(spot, 1), (option, 1)]);
    assert_eq!(
        report.refused(),
        [
            (PRIOR, "no INDICES/NIFTY chain for ChainSpot".to_string()),
            (
                PRIOR,
                "no INDICES/NIFTY chain for Option { side: Call, strike_paise: 2460000 }"
                    .to_string()
            ),
        ]
    );
}

#[test]
fn a_missing_active_chain_cannot_borrow_a_prior_chain() {
    let root = fixtures().join("archive");
    let active = sources(None, &root, Vec::new());
    let prior = sources(Some("BANKNIFTY"), &root, Vec::new());
    let ids = Registry::default();
    let mut view = View::new(Arc::new(active.open(FIRST).unwrap()), &ids);
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let option = view.track_bars(option(5_470_000), minute(), time!(15:40), 1);
    let report = warm_up(&prior, [PRIOR], &mut view, |_, _| Some(time!(15:40)));
    assert_eq!(report.shortages(), [(spot, 1), (option, 1)]);
    assert_eq!(
        report.refused(),
        [
            (PRIOR, "no active INDICES chain for ChainSpot".to_string()),
            (
                PRIOR,
                "no active INDICES chain for Option { side: Call, strike_paise: 5470000 }"
                    .to_string()
            ),
        ]
    );
    view.advance(unix_second(FIRST, time!(09:15)));
    assert!(view.bars(spot).is_none());
    assert!(view.bars(option).is_none());
}

struct VaryingChains;

impl Opens for VaryingChains {
    type Day = DayColumns;

    fn open(&self, date: Date) -> Result<DayColumns, ClockError> {
        chain_source(if date == PRIOR { "BANKNIFTY" } else { "NIFTY" }).open(date)
    }
}

#[test]
fn a_mismatch_keeps_older_matching_chain_history_available_across_expiries() {
    let active = chain_source("NIFTY").open(FIRST).unwrap();
    let older_expiry = chain_source("NIFTY").open(OLDER).unwrap().expiry_date();
    assert_ne!(active.expiry_date(), older_expiry);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(active), &ids);
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let option = view.track_bars(option(2_460_000), minute(), time!(15:40), 1);
    let report = warm_up(&VaryingChains, [OLDER, PRIOR], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(report.refused(), [
        (PRIOR, "mismatched chain for ChainSpot: expected INDICES/NIFTY, source opened INDICES/BANKNIFTY".to_string()),
        (PRIOR, "mismatched chain for Option { side: Call, strike_paise: 2460000 }: expected INDICES/NIFTY, source opened INDICES/BANKNIFTY".to_string()),
    ]);
    assert_eq!(report.read_days(), [PRIOR, OLDER]);
    assert!(report.shortages().is_empty());
    view.advance(unix_second(FIRST, time!(09:15)));
    for track in [spot, option] {
        assert_eq!(
            view.bars(track).map(|bars| bars[0].start),
            Some(unix_second(OLDER, time!(09:15)))
        );
    }
}

#[test]
fn missing_chain_tracks_do_not_block_explicit_matrix_spots_slots_or_expiries() {
    let root = fixtures().join("matrix");
    let active = sources(None, &root, Vec::new());
    let prior = sources(
        None,
        &root,
        vec![
            MatrixSource {
                kind: MatrixKind::Stocks,
                symbols: vec!["M&M".into()],
                columns: WIRE_ORDER.to_vec(),
            },
            MatrixSource {
                kind: MatrixKind::IndexFno,
                symbols: vec!["NIFTY".into()],
                columns: WIRE_ORDER.to_vec(),
            },
        ],
    );
    let first = date!(2026 - 11 - 01);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(active.open(first).unwrap()), &ids);
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:30), 1);
    let option = view.track_bars(option(2_420_000), minute(), time!(15:30), 1);
    let mut explicit = Vec::new();
    for series in [
        PriceSeries::Matrix {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            leg: Leg::Spot,
        },
        PriceSeries::Matrix {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            leg: Leg::FutCurrent,
        },
        PriceSeries::MatrixFuture {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            expiry: date!(2026 - 11 - 24),
        },
        PriceSeries::Matrix {
            kind: MatrixKind::IndexFno,
            symbol: "NIFTY".into(),
            leg: Leg::Spot,
        },
    ] {
        explicit.push(view.track_bars(series, minute(), time!(15:30), 1));
    }
    let report = warm_up(&prior, [FIRST], &mut view, |_, _| Some(time!(15:30)));
    assert_eq!(
        report.refused(),
        [
            (FIRST, "no active INDICES chain for ChainSpot".to_string()),
            (
                FIRST,
                "no active INDICES chain for Option { side: Call, strike_paise: 2420000 }"
                    .to_string()
            ),
        ]
    );
    assert_eq!(report.shortages(), [(spot, 1), (option, 1)]);
    view.advance(unix_second(first, time!(09:15)));
    for track in explicit {
        assert_eq!(
            view.bars(track).map(|bars| bars[0].start),
            Some(unix_second(FIRST, time!(09:15)))
        );
    }
}

#[test]
fn a_banknifty_view_never_accepts_nifty_chain_relative_history() {
    let ids = Registry::default();
    let mut view = View::new(
        Arc::new(chain_source("BANKNIFTY").open(PRIOR).unwrap()),
        &ids,
    );
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let option = view.track_bars(option(2_460_000), minute(), time!(15:40), 1);
    let report = warm_up(&chain_source("NIFTY"), [OLDER], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(report.shortages(), [(spot, 1), (option, 1)]);
    assert_eq!(report.refused(), [
        (OLDER, "mismatched chain for ChainSpot: expected INDICES/BANKNIFTY, source opened INDICES/NIFTY".to_string()),
        (OLDER, "mismatched chain for Option { side: Call, strike_paise: 2460000 }: expected INDICES/BANKNIFTY, source opened INDICES/NIFTY".to_string()),
    ]);
}
