use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::named;
use crate::exchange::Exchange;
use crate::greeks::priced::{SIX_DAYS_MS, priced_archive, reference, six_day_cases};
use crate::registry::table::Registry;
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::view::View;
use tempfile::TempDir;
use time::macros::{date, time};

const NUDGED: i64 = 2_455_000;

fn sessions() -> Vec<SessionRow> {
    vec![SessionRow {
        id: 11,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
        on_date: None,
    }]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }]
}

fn source_day() -> (TempDir, Arc<SourceDays>) {
    let all = reference();
    let root = priced_archive(&six_day_cases(&all), SIX_DAYS_MS, None, Some(NUDGED));
    let date = date!(2026 - 10 - 28);
    let day = DayColumns::open(root.path(), named("NIFTY"), date, &WIRE_ORDER).unwrap();
    (root, Arc::new(SourceDays::new(date, Some(day), Vec::new())))
}

fn view_of<'r>(day: &Arc<SourceDays>, registry: &'r Registry) -> View<'r, Arc<SourceDays>> {
    let mut view = View::new(Arc::clone(day), registry);
    view.advance(SIX_DAYS_MS / 1_000);
    view
}

fn shared(wave: &WavePricing, snapshot: &Snapshot<'_>) -> Option<Arc<DayPricing>> {
    wave.current().filter(|day| day.covers(snapshot))
}

#[test]
fn a_frame_is_priced_once_for_every_trial_that_reads_it_that_day() {
    let (_root, day) = source_day();
    let registry = Registry::default();
    let view = view_of(&day, &registry);
    let snapshot = view.latest().unwrap();
    let wave = WavePricing::default();
    let _day = wave.begin(&day);
    let (rates, sessions) = (rates(), sessions());
    let inputs = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let first = shared(&wave, &snapshot).unwrap().pricing(&snapshot, inputs);
    assert_eq!(first, frame_pricing(&snapshot, &rates, &sessions));
    assert!(first.is_ok(), "{first:?}");
    let unrated = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    assert_eq!(
        frame_pricing(&snapshot, &[], &sessions),
        Err(Unknown::NoRiskFreeRate)
    );
    let again = shared(&wave, &snapshot)
        .unwrap()
        .pricing(&snapshot, unrated);
    assert_eq!(again, first);
}

#[test]
fn greeks_are_kept_by_frame_side_and_position() {
    let (_root, day) = source_day();
    let registry = Registry::default();
    let view = view_of(&day, &registry);
    let snapshot = view.latest().unwrap();
    let (rates, sessions) = (rates(), sessions());
    let inputs = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let direct = frame_pricing(&snapshot, &rates, &sessions).unwrap();
    let at = snapshot.position_of(NUDGED).unwrap();
    let wave = WavePricing::default();
    let _day = wave.begin(&day);
    let shared = shared(&wave, &snapshot).unwrap();
    let reads = [(Side::Call, at), (Side::Put, at), (Side::Call, at - 1)];
    for _ in 0..2 {
        for (side, position) in reads {
            assert_eq!(
                shared.greeks(&snapshot, side, position, inputs),
                direct.greeks(&snapshot, side, position),
                "{side:?} at {position}"
            );
        }
    }
    let call = direct.greeks(&snapshot, Side::Call, at).unwrap();
    let put = direct.greeks(&snapshot, Side::Put, at).unwrap();
    assert_ne!(call.iv, put.iv);
}

#[test]
fn another_days_frames_and_a_finished_day_are_never_answered() {
    let (_root, day) = source_day();
    let (_other_root, other) = source_day();
    let registry = Registry::default();
    let view = view_of(&day, &registry);
    let other_view = view_of(&other, &registry);
    let (snapshot, elsewhere) = (view.latest().unwrap(), other_view.latest().unwrap());
    let wave = WavePricing::default();
    assert!(shared(&wave, &snapshot).is_none());
    let begun = wave.begin(&day);
    assert!(shared(&wave, &snapshot).is_some());
    assert!(shared(&wave, &elsewhere).is_none());
    drop(begun);
    assert!(shared(&wave, &snapshot).is_none());
}
