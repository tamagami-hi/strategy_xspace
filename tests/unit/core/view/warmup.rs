use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::support::fixtures;
use crate::clock::{ClockError, DaySource};
use crate::registry::support::three_roots;
use crate::registry::table::Registry;
use crate::view::bars::Timeframe;
use std::num::NonZeroU16;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use time::macros::{date, time};

const FIRST: Date = date!(2026 - 10 - 29);

#[derive(Debug)]
struct WatchedDay {
    day: DayColumns,
    alive: Arc<AtomicUsize>,
}

impl Drop for WatchedDay {
    fn drop(&mut self) {
        self.alive.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Holds for Arc<WatchedDay> {
    fn date(&self) -> Date {
        self.day.date()
    }
    fn chain(&self) -> Option<&DayColumns> {
        Some(&self.day)
    }
    fn matrices(&self) -> &[MatrixDay] {
        &[]
    }
}

struct WatchedSource {
    source: DaySource,
    read: Mutex<Vec<Date>>,
    alive: Arc<AtomicUsize>,
    maximum: AtomicUsize,
}

impl Opens for WatchedSource {
    type Day = WatchedDay;
    fn open(&self, date: Date) -> Result<Self::Day, ClockError> {
        self.read.lock().unwrap().push(date);
        let day = self.source.open(date)?;
        let live = self.alive.fetch_add(1, Ordering::SeqCst) + 1;
        self.maximum.fetch_max(live, Ordering::SeqCst);
        Ok(WatchedDay {
            day,
            alive: Arc::clone(&self.alive),
        })
    }
}

fn source(archive: &std::path::Path) -> WatchedSource {
    WatchedSource {
        source: DaySource {
            archive: archive.to_path_buf(),
            underlying: crate::archive::support::named("NIFTY"),
            columns: WIRE_ORDER.to_vec(),
            day_budget_bytes: 160 * 1024 * 1024,
        },
        read: Mutex::new(Vec::new()),
        alive: Arc::new(AtomicUsize::new(0)),
        maximum: AtomicUsize::new(0),
    }
}

fn minute() -> Timeframe {
    Timeframe::Minutes(NonZeroU16::new(1).unwrap())
}

#[test]
fn warmup_discovers_newest_first_but_exposes_samples_oldest_first_one_day_at_a_time() {
    let source = source(&fixtures().join("archive"));
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(FIRST).unwrap()), &ids);
    source.read.lock().unwrap().clear();
    let track = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 2);
    let dates = [
        date!(2026 - 08 - 27),
        FIRST,
        date!(2026 - 08 - 31),
        date!(2026 - 09 - 01),
        date!(2026 - 09 - 01),
        date!(2026 - 11 - 01),
    ];
    let report = warm_up(&source, dates, &mut view, |_, _| Some(time!(15:40)));
    assert_eq!(
        report.read_days(),
        [date!(2026 - 09 - 01), date!(2026 - 08 - 31)]
    );
    assert_eq!(*source.read.lock().unwrap(), report.read_days());
    assert!(report.refused().is_empty());
    assert!(report.shortages().is_empty());
    assert_eq!(source.maximum.load(Ordering::SeqCst), 2);
    assert_eq!(source.alive.load(Ordering::SeqCst), 1);
    assert_eq!(view.now(), None);
    view.advance(1_793_245_500);
    assert_eq!(
        view.bars(track)
            .map(|bars| bars.iter().map(|b| b.start).collect::<Vec<_>>()),
        Some(vec![1_788_147_900, 1_788_234_300])
    );
    assert!(view.latest().is_some_and(|s| s.date() == FIRST));
    assert!(view.at(1_788_234_300).is_none());
}

#[test]
fn missing_and_refused_warmup_days_are_named_and_do_not_stop_older_days() {
    let root = three_roots();
    let bad = fixtures().join("broken/unknown_schema/INDICES/NIFTY/2026-09-02.bin.zst");
    std::fs::copy(bad, root.path().join("INDICES/NIFTY/2026-09-02.bin.zst")).unwrap();
    let source = source(root.path());
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(FIRST).unwrap()), &ids);
    view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let report = warm_up(
        &source,
        [
            date!(2026 - 09 - 01),
            date!(2026 - 09 - 03),
            date!(2026 - 09 - 02),
        ],
        &mut view,
        |_, _| Some(time!(15:40)),
    );
    assert_eq!(
        report.read_days(),
        [
            date!(2026 - 09 - 03),
            date!(2026 - 09 - 02),
            date!(2026 - 09 - 01)
        ]
    );
    assert_eq!(report.refused().len(), 2);
    assert!(
        report.refused()[0]
            .1
            .contains("no NIFTY file for 2026-09-03")
    );
    assert_eq!(
        report.refused()[1].1,
        "INDICES/NIFTY/2026-09-02.bin.zst is refused: the header names schema 3, which the reader does not know"
    );
    assert!(report.shortages().is_empty());
}

#[test]
fn each_series_needs_known_bars_and_shortages_remain_unknown_until_new_bars_close() {
    let source = source(&fixtures().join("archive"));
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(FIRST).unwrap()), &ids);
    let spot = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let option = view.track_bars(
        PriceSeries::Option {
            side: crate::archive::chain::columns::Side::Call,
            strike_paise: 2_420_000,
        },
        minute(),
        time!(15:40),
        1,
    );
    let report = warm_up(
        &source,
        [
            date!(2026 - 08 - 27),
            date!(2026 - 09 - 01),
            date!(2026 - 08 - 31),
        ],
        &mut view,
        |_, _| Some(time!(15:40)),
    );
    assert_eq!(report.shortages(), [(option, 1)]);
    assert_eq!(report.read_days().len(), 3);
    view.advance(1_793_245_500);
    assert_eq!(view.bars(spot).map(|bars| bars.len()), Some(1));
    assert!(view.bars(option).is_none());
    view.advance(1_793_245_559);
    assert!(view.bars(option).is_none());
    view.advance(1_793_245_560);
    assert_eq!(view.bars(option).map(|bars| bars.len()), Some(1));
}

#[test]
fn the_first_archive_day_leaves_warmup_short_and_never_opens_today_or_tomorrow() {
    let source = source(&fixtures().join("archive"));
    let first = date!(2026 - 08 - 27);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(first).unwrap()), &ids);
    source.read.lock().unwrap().clear();
    let track = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 3);
    let report = warm_up(
        &source,
        [first, date!(2026 - 08 - 28)],
        &mut view,
        |_, _| Some(time!(15:40)),
    );
    assert_eq!(report.shortages(), [(track, 3)]);
    assert!(report.read_days().is_empty());
    assert!(source.read.lock().unwrap().is_empty());
    view.advance(1_787_802_300 + 660);
    assert_eq!(view.bar_shortage(track), Some(1));
    assert!(view.bars(track).is_none());
}

#[test]
fn warmup_uses_each_dates_configured_close_and_names_a_missing_close() {
    let source = source(&fixtures().join("archive"));
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(FIRST).unwrap()), &ids);
    let track = view.track_bars(PriceSeries::ChainSpot, Timeframe::Session, time!(15:40), 1);
    let report = warm_up(
        &source,
        [date!(2026 - 08 - 31), date!(2026 - 09 - 01)],
        &mut view,
        |date, _| (date == date!(2026 - 08 - 31)).then_some(time!(15:30)),
    );
    assert_eq!(report.refused().len(), 1);
    assert!(report.refused()[0].1.contains("no session close"));
    view.advance(1_793_245_500);
    assert_eq!(
        view.bars(track).map(|bars| bars[0].end),
        Some(1_788_170_400)
    );
    assert!(report.shortages().is_empty());
}

#[test]
fn a_matrix_warmup_names_missing_source_days_and_keeps_its_shortage_unknown() {
    use crate::archive::layout::MatrixKind;
    use crate::archive::matrix::columns::Leg;
    use crate::clock::sources::{MatrixSource, Sources};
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
    let mut view = View::new(Arc::new(sources.open(FIRST).unwrap()), &ids);
    let track = view.track_bars(
        PriceSeries::Matrix {
            kind: MatrixKind::Stocks,
            symbol: "M&M".into(),
            leg: Leg::Spot,
        },
        minute(),
        time!(15:30),
        1,
    );
    let report = warm_up(
        &sources,
        [
            date!(2026 - 08 - 31),
            FIRST,
            date!(2026 - 09 - 01),
            date!(2026 - 10 - 30),
        ],
        &mut view,
        |_, _| Some(time!(15:30)),
    );
    assert_eq!(
        report.read_days(),
        [date!(2026 - 09 - 01), date!(2026 - 08 - 31)]
    );
    assert_eq!(report.refused().len(), 2);
    assert_eq!(report.refused()[0].1, "no STOCKS file for 2026-09-01");
    assert_eq!(report.shortages(), [(track, 1)]);
    view.advance(1_793_245_559);
    assert!(view.bars(track).is_none());
    view.advance(1_793_245_560);
    assert_eq!(view.bars(track).map(|bars| bars.len()), Some(1));
}

struct LaterSource(DaySource);

impl Opens for LaterSource {
    type Day = DayColumns;
    fn open(&self, _: Date) -> Result<Self::Day, ClockError> {
        self.0.open(FIRST)
    }
}

#[test]
fn a_source_that_returns_a_later_day_cannot_seed_warmup() {
    let source = LaterSource(source(&fixtures().join("archive")).source);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(source.open(FIRST).unwrap()), &ids);
    let track = view.track_bars(PriceSeries::ChainSpot, minute(), time!(15:40), 1);
    let report = warm_up(&source, [date!(2026 - 09 - 01)], &mut view, |_, _| {
        Some(time!(15:40))
    });
    assert_eq!(
        report.refused(),
        [(
            date!(2026 - 09 - 01),
            "warm-up requested 2026-09-01, source opened 2026-10-29".to_string()
        )]
    );
    assert_eq!(report.shortages(), [(track, 1)]);
    view.advance(1_793_245_500);
    assert!(view.bars(track).is_none());
}

#[path = "warmup/identity.rs"]
mod identity;
