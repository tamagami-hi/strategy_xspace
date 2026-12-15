use super::*;
use crate::view::bars::Sample;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const TOLERANCE: f64 = 1e-9;

#[derive(Debug, Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
struct Case {
    name: String,
    open: u64,
    readings: Vec<Reading>,
    vwap: Vec<Expected>,
}

#[derive(Debug, Deserialize)]
struct Reading {
    second: u64,
    price: Option<i64>,
    legs: Vec<String>,
    volumes: BTreeMap<String, u64>,
}

#[derive(Debug, Deserialize)]
struct Expected {
    second: u64,
    paise: Option<f64>,
}

fn fixture() -> Fixture {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/vwap/minute_vwap.json");
    let text = std::fs::read_to_string(path).expect("the VWAP fixture reads");
    serde_json::from_str(&text).expect("the VWAP fixture parses")
}

fn legs_of(names: &[String]) -> Legs<&str> {
    match names {
        [one] => Legs::One(one.as_str()),
        [call, put] => Legs::Pair(call.as_str(), put.as_str()),
        other => panic!("a reading weighs one or two legs, not {}", other.len()),
    }
}

fn stamps_of(case: &Case) -> Vec<Stamp> {
    let mut vwap = MinuteVwap::from(case.open);
    let mut stamps = Vec::new();
    for reading in &case.readings {
        stamps.extend(vwap.reach(reading.second));
        for (name, volume) in &reading.volumes {
            vwap.volume(reading.second, name.as_str(), *volume);
        }
        if let Some(price) = reading.price {
            vwap.price(reading.second, price, legs_of(&reading.legs));
        }
    }
    stamps.extend(vwap.reach(u64::MAX));
    stamps
}

fn agrees(found: Option<f64>, expected: Option<f64>) -> bool {
    match (found, expected) {
        (Some(found), Some(expected)) => (found - expected).abs() <= TOLERANCE,
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn every_worked_case_reads_its_stamps() {
    let cases = fixture().cases;
    assert!(cases.len() >= 9);
    for case in &cases {
        let stamps = stamps_of(case);
        for expected in &case.vwap {
            let found = stamp_by(&stamps, expected.second);
            assert!(
                agrees(found, expected.paise),
                "{}: at {} found {found:?}, expected {:?}",
                case.name,
                expected.second,
                expected.paise
            );
        }
    }
}

#[test]
fn spikes_worked_example_is_105_and_a_third() {
    let cases = fixture().cases;
    let worked = cases
        .iter()
        .find(|case| case.name.starts_with("spike's worked example"));
    let stamps = stamps_of(worked.expect("the worked example is in the fixture"));
    let vwap = stamp_by(&stamps, 33_480).expect("known once a minute weighs");
    assert!((vwap / 100.0 - 105.333_333_333).abs() < 1e-6);
}

#[test]
fn a_stamp_reads_the_minute_its_reach_completes() {
    let mut vwap = MinuteVwap::from(0);
    vwap.price(0, 100, Legs::One(()));
    vwap.volume(0, (), 5);
    assert_eq!(vwap.reach(59), None);
    assert_eq!(
        vwap.reach(60),
        Some(Stamp {
            end: 60,
            vwap: None
        })
    );
    vwap.volume(60, (), 15);
    vwap.price(61, 120, Legs::One(()));
    assert_eq!(vwap.stamp(), None);
    assert_eq!(
        vwap.reach(150),
        Some(Stamp {
            end: 120,
            vwap: Some(120.0)
        })
    );
    assert_eq!(vwap.stamp(), Some(120.0));
    assert_eq!(vwap.reach(400), None);
}

#[test]
fn a_reading_before_the_open_is_no_reading() {
    let mut vwap = MinuteVwap::from(120);
    vwap.volume(60, (), 1);
    vwap.price(119, 10, Legs::One(()));
    assert_eq!(vwap.reach(200), None);
}

#[test]
fn nothing_is_stamped_by_a_second_before_the_first_minute_ends() {
    let stamps = [Stamp {
        end: 60,
        vwap: Some(1.0),
    }];
    assert_eq!(stamp_by(&stamps, 59), None);
    assert_eq!(stamp_by(&stamps, 60), Some(1.0));
    assert_eq!(stamp_by(&[], 60), None);
}

fn samples_of(case: &Case) -> Option<Vec<Sample>> {
    case.readings
        .iter()
        .map(|reading| match reading.legs.as_slice() {
            [one] => Some(Sample {
                second: reading.second,
                ltp: reading.price,
                volume: reading.volumes.get(one).copied(),
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn one_instruments_samples_give_every_one_leg_case_its_stamps() {
    let cases = fixture().cases;
    let single: Vec<(&Case, Vec<Sample>)> = cases
        .iter()
        .filter_map(|case| Some((case, samples_of(case)?)))
        .collect();
    assert!(single.len() >= 6);
    for (case, samples) in single {
        let stamps = minute_stamps(case.open, &samples);
        for expected in &case.vwap {
            let found = stamp_by(&stamps, expected.second);
            assert!(
                agrees(found, expected.paise),
                "{}: at {} found {found:?}",
                case.name,
                expected.second
            );
        }
    }
}

#[test]
fn a_stamp_never_reads_a_sample_at_or_after_its_minutes_end() {
    let at = |second: u64, ltp: i64, volume: u64| Sample {
        second,
        ltp: Some(ltp),
        volume: Some(volume),
    };
    let day = [
        at(0, 100, 10),
        at(60, 120, 30),
        at(119, 130, 50),
        at(120, 999, 9_999),
    ];
    let whole = minute_stamps(0, &day);
    let cut = minute_stamps(0, &day[..3]);
    assert_eq!(stamp_by(&whole, 120), Some(130.0));
    assert_eq!(stamp_by(&whole, 120), stamp_by(&cut, 120));
    assert_eq!(stamp_by(&whole, 179), Some(130.0));
}

fn bar(end: u64, price: Option<i64>, weight: u64) -> Bar {
    Bar { end, price, weight }
}

#[test]
fn a_bars_vwap_weighs_each_bar_after_the_first_priced_one_by_its_own_weight_at_its_end() {
    let stamps = bar_stamps([
        bar(60, Some(100), 3),
        bar(120, Some(200), 1),
        bar(180, Some(300), 3),
    ]);
    assert_eq!(
        stamps,
        [
            Stamp {
                end: 60,
                vwap: None
            },
            Stamp {
                end: 120,
                vwap: Some(200.0)
            },
            Stamp {
                end: 180,
                vwap: Some(275.0)
            },
        ]
    );
}

#[test]
fn bars_give_the_vwap_seconds_give_over_the_same_minutes_the_first_priced_one_weighing_nothing() {
    let minutes = [(None, 5), (Some(100), 4), (Some(200), 2), (Some(150), 6)];
    let bars = minutes
        .iter()
        .zip(1..)
        .map(|((price, weight), minute)| bar(60 * minute, *price, *weight));
    let by_bars = bar_stamps(bars);
    let seconds: Vec<Sample> = minutes
        .iter()
        .zip(1..)
        .scan(0, |traded, ((price, weight), minute)| {
            *traded += weight;
            Some(Sample {
                second: 60 * minute - 1,
                ltp: *price,
                volume: Some(*traded),
            })
        })
        .collect();
    let by_seconds = minute_stamps(0, &seconds);
    let read = |stamps: &[Stamp]| -> Vec<Option<f64>> {
        (1..=4)
            .map(|minute| stamp_by(stamps, 60 * minute))
            .collect()
    };
    assert_eq!(read(&by_bars), [None, None, Some(200.0), Some(162.5)]);
    assert_eq!(read(&by_bars), read(&by_seconds));
}

#[test]
fn a_bar_vwap_is_unknown_until_weighed_and_a_weightless_bar_leaves_it() {
    let stamps = bar_stamps([
        bar(60, Some(100), 0),
        bar(120, None, 7),
        bar(180, Some(90), 2),
        bar(240, Some(500), 0),
        bar(300, None, 4),
    ]);
    let vwaps: Vec<Option<f64>> = stamps.iter().map(|stamp| stamp.vwap).collect();
    assert_eq!(vwaps, [None, None, Some(90.0), Some(90.0), Some(90.0)]);
    let ends: Vec<u64> = stamps.iter().map(|stamp| stamp.end).collect();
    assert_eq!(ends, [60, 120, 180, 240, 300]);
    assert_eq!(stamp_by(&stamps, 179), None);
    assert_eq!(stamp_by(&stamps, 180), Some(90.0));
}

#[test]
fn a_candle_minute_s_price_in_the_vwap_is_its_close_not_its_last_extreme() {
    let open = 1_793_245_500;
    let at = |offset: u64, ltp: i64, volume: u64| Sample {
        second: open + offset,
        ltp: Some(ltp),
        volume: Some(volume),
    };
    let walked = [
        at(15, 100, 10),
        at(30, 90, 10),
        at(45, 120, 10),
        at(60, 105, 10),
        at(75, 100, 20),
        at(90, 80, 20),
        at(105, 130, 20),
        at(120, 110, 30),
        at(135, 100, 30),
    ];
    let stamps = closing_minute_stamps(open, &walked);
    assert_eq!(stamp_by(&stamps, open + 120), Some(110.0));
    assert_eq!(stamp_by(&stamps, open + 119), None);
}
