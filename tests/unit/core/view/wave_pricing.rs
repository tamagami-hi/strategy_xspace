use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::support::named;
use crate::exchange::Exchange;
use crate::greeks::priced::{SIX_DAYS_MS, priced_archive, reference, six_day_cases};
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

fn view_of(day: &Arc<SourceDays>) -> View<Arc<SourceDays>> {
    let mut view = View::new(Arc::clone(day));
    view.advance(SIX_DAYS_MS / 1_000);
    view
}

fn shared(wave: &WavePricing, snapshot: &Snapshot<'_>) -> Option<Arc<DayPricing>> {
    wave.current().filter(|day| day.covers(snapshot))
}

#[test]
fn a_frame_is_priced_once_for_every_trial_that_reads_it_that_day() {
    let (_root, day) = source_day();
    let view = view_of(&day);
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
    let view = view_of(&day);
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
    let view = view_of(&day);
    let other_view = view_of(&other);
    let (snapshot, elsewhere) = (view.latest().unwrap(), other_view.latest().unwrap());
    let wave = WavePricing::default();
    assert!(shared(&wave, &snapshot).is_none());
    let begun = wave.begin(&day);
    assert!(shared(&wave, &snapshot).is_some());
    assert!(shared(&wave, &elsewhere).is_none());
    drop(begun);
    assert!(shared(&wave, &snapshot).is_none());
}

fn priced_sweep(lots: &[&str]) -> u32 {
    use crate::backtest::candle::CandleRun;
    use crate::backtest::candle_trials::run_trials_on_candles;
    use crate::backtest::input::{AdminRows, Extras, RunInput};
    use crate::backtest::ohlc_support::{
        OhlcBench, THURSDAY, WEDNESDAY, candles, leg, ohlc_fields, put_credit, run_week,
    };
    use crate::backtest::support::{read_only, strategy};
    use crate::backtest::trials::Trial;
    use crate::candles::delta::DeltaForm;
    use crate::candles::path::PathOrder;
    use crate::spec::values::{ParamValue, ParamValues};
    use serde_json::json;
    use std::sync::atomic::AtomicBool;
    let mut spec = put_credit();
    let by_delta = json!({ "type": "closest_delta", "target": 0.32 });
    let option = |side: &str| json!({ "type": "option", "side": side });
    spec["legs"] = json!([
        leg("ce", option("CE"), "sell", by_delta.clone()),
        leg("pe", option("PE"), "sell", by_delta),
    ]);
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    spec["overall_risk"] = serde_json::Value::Null;
    spec["parameters"] =
        json!({ "lots": { "value": 1, "sweep": { "from": 1, "to": 2, "step": 1 } } });
    let document = read_only(&spec);
    let mut bench = OhlcBench::new();
    bench.rates = rates();
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let catalogue = bench.catalogue(&root, &fields);
    let on = CandleRun {
        delta: DeltaForm::Black76,
        ..candles(&root, PathOrder::Adverse)
    };
    let picks: Vec<ParamValues> = lots
        .iter()
        .map(|lots| {
            let value = ParamValue::Number((*lots).to_string());
            std::collections::BTreeMap::from([("lots".to_string(), value)])
        })
        .collect();
    let folders: Vec<TempDir> = picks.iter().map(|_| tempfile::tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = picks
        .iter()
        .zip(&folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let scratch = tempfile::tempdir().unwrap();
    let input = RunInput {
        document: &document,
        strategy: strategy(),
        fields,
        brokerage: None,
        archive: &bench.archive,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &bench.holidays,
            ticks: &[],
        },
        catalogue: &catalogue,
        folder: scratch.path(),
        store: None,
    };
    let extras = Extras {
        risk_free_rates: &bench.rates,
        ..Extras::default()
    };
    crate::greeks::pricings::take();
    let mut traded = 0;
    run_trials_on_candles(
        &input,
        &on,
        &extras,
        &trials,
        1,
        (&mut |_| {}, &mut |_, summary| traded += summary.days_traded),
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(traded > 0);
    crate::greeks::pricings::take()
}

#[test]
fn two_candle_trials_in_a_wave_price_each_close_once() {
    let alone = priced_sweep(&["1"]);
    assert!(alone > 0);
    assert_eq!(priced_sweep(&["1", "2"]), alone);
}
