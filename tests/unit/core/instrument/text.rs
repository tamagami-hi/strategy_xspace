use crate::archive::support::fixtures;
use crate::backtest::support::golden::key_text;
use crate::instrument::{Exchange, InstrumentKey, KeyError, Kind, OptionSide};
use crate::registry::log::read_log;
use std::fs;
use std::path::PathBuf;
use time::macros::date;

const SWITCH: &str = "SSP_WRITE_FIXTURE_KEYS";

fn keys_file() -> PathBuf {
    fixtures().join("keys").join("fixture_keys.txt")
}

fn golden_registry_keys() -> Vec<String> {
    let folder = fixtures().join("registry");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("registry.v1") && name.ends_with(".log"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 5, "{names:?}");
    names
        .iter()
        .flat_map(|name| {
            let registry = read_log(&fs::read(folder.join(name)).unwrap()).registry;
            registry
                .keys()
                .map(|(_, key)| key_text(key))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn listed_keys() -> Vec<String> {
    fs::read_to_string(keys_file())
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_fixture_keys_file_lists_every_key_of_the_golden_registries() {
    let expected = golden_registry_keys();
    if std::env::var_os(SWITCH).is_some() {
        fs::write(keys_file(), expected.join("\n") + "\n").unwrap();
    }
    let listed = listed_keys();
    let first = expected
        .iter()
        .zip(&listed)
        .position(|(wanted, line)| wanted != line)
        .unwrap_or(expected.len().min(listed.len()));
    assert_eq!(
        listed.get(first),
        expected.get(first),
        "fixture_keys.txt differs from the golden registries at line {}; set {SWITCH} to rewrite it",
        first + 1
    );
    assert_eq!(listed.len(), expected.len());
}

#[test]
fn every_fixture_key_prints_back_to_its_own_text() {
    let listed = listed_keys();
    assert!(listed.len() > 245, "{}", listed.len());
    for text in &listed {
        let key = InstrumentKey::parse(text);
        assert_eq!(key.map(|key| key.to_string()), Ok(text.clone()), "{text}");
        let key = key.unwrap();
        assert_eq!(InstrumentKey::parse(&key.to_string()), Ok(key), "{text}");
    }
}

#[test]
fn the_readme_examples_parse_to_their_fields() {
    use Exchange::{Bfo, Nfo, Nse};
    use OptionSide::{Ce, None as Neither};
    let examples = [
        ("IDX:NSE:NIFTY", Kind::Idx, Nse, "NIFTY", None, 0, Neither),
        (
            "IDX:NSE:INDIAVIX",
            Kind::Idx,
            Nse,
            "INDIAVIX",
            None,
            0,
            Neither,
        ),
        ("EQ:NSE:M&M", Kind::Eq, Nse, "M&M", None, 0, Neither),
        (
            "FUT:NFO:NIFTY:2026-11-27",
            Kind::Fut,
            Nfo,
            "NIFTY",
            Some(date!(2026 - 11 - 27)),
            0,
            Neither,
        ),
        (
            "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
            Kind::Opt,
            Nfo,
            "NIFTY",
            Some(date!(2026 - 11 - 03)),
            2_420_000,
            Ce,
        ),
        (
            "SFUT:BFO:INFY:2026-11-26",
            Kind::Sfut,
            Bfo,
            "INFY",
            Some(date!(2026 - 11 - 26)),
            0,
            Neither,
        ),
        (
            "SOPT:NFO:M&M:2026-12-29:350000:CE",
            Kind::Sopt,
            Nfo,
            "M&M",
            Some(date!(2026 - 12 - 29)),
            350_000,
            Ce,
        ),
    ];
    for (text, kind, exchange, name, expiry, strike_paise, side) in examples {
        let key = InstrumentKey::parse(text);
        assert!(key.is_ok(), "{text}: {key:?}");
        let key = key.unwrap();
        assert_eq!(key.kind(), kind, "{text}");
        assert_eq!(key.exchange(), exchange, "{text}");
        assert_eq!(key.name(), name, "{text}");
        assert_eq!(key.expiry(), expiry, "{text}");
        assert_eq!(key.strike_paise(), strike_paise, "{text}");
        assert_eq!(key.side(), side, "{text}");
        assert_eq!(key.to_string(), text);
    }
}

#[test]
fn the_four_symbols_with_and_or_dash_round_trip() {
    let expiry = date!(2026 - 12 - 29);
    for name in ["M&M", "BAJAJ-AUTO", "GVT&D", "NAM-INDIA"] {
        let keys = [
            (
                InstrumentKey::new(Kind::Eq, Exchange::Nse, name, None, 0, OptionSide::None),
                format!("EQ:NSE:{name}"),
            ),
            (
                InstrumentKey::new(
                    Kind::Sfut,
                    Exchange::Nfo,
                    name,
                    Some(expiry),
                    0,
                    OptionSide::None,
                ),
                format!("SFUT:NFO:{name}:2026-12-29"),
            ),
            (
                InstrumentKey::new(
                    Kind::Sopt,
                    Exchange::Nfo,
                    name,
                    Some(expiry),
                    350_000,
                    OptionSide::Pe,
                ),
                format!("SOPT:NFO:{name}:2026-12-29:350000:PE"),
            ),
        ];
        for (key, text) in keys {
            let key = key.unwrap();
            assert_eq!(key.to_string(), text);
            assert_eq!(InstrumentKey::parse(&text), Ok(key), "{text}");
        }
    }
}

#[test]
fn a_text_not_written_as_a_key_writes_it_is_refused_naming_its_field() {
    let refused = [
        ("OPT:NFO:NIFTY:2026-11-03:0420000:CE", "strike_paise"),
        ("OPT:NFO:NIFTY:2026-11-03:+420000:CE", "strike_paise"),
        ("OPT:NFO:NIFTY:2026-11-03::CE", "strike_paise"),
        ("OPT:NFO:NIFTY:2026-11-03:420000:ce", "side"),
        ("OPT:NFO:NIFTY:2026-1-03:420000:CE", "expiry"),
        ("OPT:NFO:NIFTY:2026-02-30:420000:CE", "expiry"),
        ("OPT:NSE:NIFTY:2026-11-03:420000:CE", "exchange"),
        ("OPT:nfo:NIFTY:2026-11-03:420000:CE", "exchange"),
        ("EQ:NSE:A:B", "fields"),
        ("EQ:NSE", "fields"),
        ("OPT:NFO:NIFTY:2026-11-03:420000", "fields"),
        ("EQ:NSE:", "name"),
    ];
    for (text, field) in refused {
        let parsed = InstrumentKey::parse(text);
        assert_eq!(parsed, Err(KeyError::Malformed { field }), "{text}");
        let error = parsed.unwrap_err();
        assert_eq!(error.code(), "key_malformed");
        assert!(error.to_string().starts_with("key_malformed"), "{error}");
        assert!(error.to_string().contains(field), "{error}");
    }
    let error = InstrumentKey::parse("OPT:NFO:NIFTY:2026-11-03:4294967296:CE").unwrap_err();
    assert_eq!(
        error,
        KeyError::OutOfRange {
            field: "strike_paise"
        }
    );
    assert_eq!(error.code(), "key_out_of_range");
    assert!(error.to_string().starts_with("key_out_of_range"), "{error}");
    let error = InstrumentKey::parse("EQ:NSE:ABCDEFGHIJKLMNOP").unwrap_err();
    assert_eq!(error, KeyError::OutOfRange { field: "name" });
}

#[test]
fn an_unknown_kind_is_key_unknown_kind() {
    for text in ["BOND:NSE:X", "idx:NSE:NIFTY", "", "NIFTY"] {
        let parsed = InstrumentKey::parse(text);
        assert_eq!(parsed, Err(KeyError::UnknownKind), "{text:?}");
        let error = parsed.unwrap_err();
        assert_eq!(error.code(), "key_unknown_kind");
        let message = error.to_string();
        assert!(message.starts_with("key_unknown_kind"), "{message}");
        for kind in ["IDX", "EQ", "FUT", "OPT", "SFUT", "SOPT"] {
            assert!(message.contains(kind), "{message}");
        }
    }
}

#[test]
fn an_all_digits_text_is_malformed_before_its_kind() {
    for text in ["72", "1042"] {
        let parsed = InstrumentKey::parse(text);
        assert_eq!(parsed, Err(KeyError::NumericId), "{text}");
        let error = parsed.unwrap_err();
        assert_eq!(error.code(), "key_malformed");
        let message = error.to_string();
        assert!(message.starts_with("key_malformed"), "{message}");
        assert!(message.contains("a number is not a key"), "{message}");
        assert!(message.contains("IDX:NSE:NIFTY"), "{message}");
    }
}
