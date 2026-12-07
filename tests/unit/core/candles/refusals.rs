use super::*;
use crate::candles::header::Schema;
use crate::candles::support::{candle_fixtures, manifest, number};
use std::collections::BTreeSet;

fn outcome(root: &Path, relative: &str) -> Result<(usize, BTreeMap<String, u64>), String> {
    let place =
        Place::of_relative(Path::new(relative)).expect("a broken copy's path names its place");
    let named = |refused: &BTreeMap<CandleRefusal, u64>| {
        refused
            .iter()
            .map(|(kind, n)| (kind.name().to_string(), *n))
            .collect()
    };
    match Schema::of(place.segment) {
        Schema::Chain => read_chain(root, &place)
            .map(|day| (day.reading.frames.len(), named(&day.reading.refused))),
        Schema::Candles => read_candles(root, &place, Rows::All)
            .map(|day| (day.reading.frames.len(), named(&day.reading.refused))),
    }
    .map_err(|error| error.kind().to_string())
}

#[test]
fn every_broken_copy_is_refused_as_its_case_names() {
    for case in manifest()["broken"].as_array().unwrap() {
        let root = candle_fixtures().join(case["root"].as_str().unwrap());
        let found = outcome(&root, case["path"].as_str().unwrap());
        let expect = &case["expect"];
        let name = case["case"].as_str().unwrap();
        match expect["file"].as_str() {
            Some(kind) => assert_eq!(found, Err(kind.to_string()), "{name}"),
            None => {
                let refused = expect["refused"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(kind, n)| (kind.clone(), number(n)))
                    .collect();
                assert_eq!(
                    found,
                    Ok((number(&expect["frames"]) as usize, refused)),
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn the_broken_copies_cover_every_refusal_the_reader_names() {
    let mut named = BTreeSet::new();
    for case in manifest()["broken"].as_array().unwrap() {
        let expect = &case["expect"];
        match expect["file"].as_str() {
            Some(kind) => {
                named.insert(kind.to_string());
            }
            None => named.extend(expect["refused"].as_object().unwrap().keys().cloned()),
        }
    }
    let frames = [
        CandleRefusal::ShortPayload,
        CandleRefusal::VectorLength,
        CandleRefusal::TrailingBytes,
        CandleRefusal::UnknownTag,
        CandleRefusal::SecondHeader,
        CandleRefusal::StampRepeated,
        CandleRefusal::StampDescending,
        CandleRefusal::OffDate,
        CandleRefusal::OffMinute,
        CandleRefusal::FlagOffValue,
        CandleRefusal::UnknownFlag,
        CandleRefusal::AxisEmpty,
        CandleRefusal::AxisTooWide,
        CandleRefusal::AxisNotPositive,
        CandleRefusal::AxisNotAscending,
        CandleRefusal::AxisChanged,
    ];
    let files = [
        "zstd",
        "empty",
        "first_tag",
        "unknown_version",
        "other_schema",
        "header_mismatch",
        "torn_tail",
    ];
    let mut wanted: BTreeSet<String> = frames.iter().map(|kind| kind.name().to_string()).collect();
    wanted.extend(files.iter().map(|kind| kind.to_string()));
    assert_eq!(named, wanted);
}
