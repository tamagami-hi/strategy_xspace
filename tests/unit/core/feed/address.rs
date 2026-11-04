use super::*;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use std::fs;

fn registry() -> Registry {
    read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry
}

fn underlying(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap()
}

#[test]
fn every_spelling_of_the_golden_registry_parses_back_to_its_key() {
    let registry = registry();
    for (id, key) in registry.keys() {
        assert_eq!(Key::parse(&key.spelling()).as_ref(), Some(key), "{id}");
    }
}

#[test]
fn a_spelling_with_anything_out_of_place_is_no_key() {
    for text in [
        "",
        "OPT:NFO:NIFTY",
        "OPT:NFO:NIFTY:2026-11-03:2420000:XX",
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE:more",
        "OPT:BFO:NIFTY:2026-11-03:2420000:CE",
        "OPT:NFO:NIFTY:2026-11-03:02420000:CE",
    ] {
        assert_eq!(Key::parse(text), None, "{text}");
    }
}

#[test]
fn an_address_is_an_id_or_a_key_and_a_key_not_registered_invents_no_id() {
    let registry = registry();
    let by_id = Instrument::resolve(&registry, "72").unwrap();
    assert_eq!(by_id.security_id, Some(72));
    let by_key = Instrument::resolve(&registry, &by_id.key.spelling()).unwrap();
    assert_eq!(by_key, by_id);
    let unseen = "OPT:NFO:NIFTY:2031-01-01:2420000:CE";
    let fresh = Instrument::resolve(&registry, unseen).unwrap();
    assert_eq!(fresh.security_id, None);
    assert_eq!(fresh.key.spelling(), unseen);
    for text in ["999999", "nothing", "99999999999999"] {
        let error = Instrument::resolve(&registry, text).unwrap_err();
        assert_eq!(error.code(), "unknown_security", "{text}");
    }
}

#[test]
fn each_id_has_one_canonical_source_and_another_only_by_asking() {
    let registry = registry();
    let spot = registry.key(1).unwrap();
    let nifty = Origin::Chain(underlying("NIFTY"));
    let fno = Origin::Matrix(MatrixKind::IndexFno);
    assert_eq!(Origin::of(spot, None), Ok(nifty));
    assert_eq!(Origin::of(spot, Some(fno)), Ok(fno));
    assert_eq!(Origin::of(&Key::IndiaVix, None), Ok(nifty));
    let bank = Origin::Chain(underlying("BANKNIFTY"));
    assert_eq!(Origin::of(&Key::IndiaVix, Some(bank)), Ok(bank));
    let stock = Key::Stock {
        symbol: "ABB".to_string(),
    };
    assert_eq!(
        Origin::of(&stock, None),
        Ok(Origin::Matrix(MatrixKind::Stocks))
    );
    assert_eq!(
        Origin::of(&stock, Some(nifty)).unwrap_err().code(),
        "bad_request"
    );
}

#[test]
fn an_origin_is_named_as_the_envelope_names_it() {
    for text in ["chain:NIFTY", "index_fno", "stocks"] {
        assert_eq!(Origin::parse(text).unwrap().name(), text);
    }
    assert_eq!(
        Origin::parse("chain:NIFTY").unwrap().qualifier(),
        "INDICES/NIFTY"
    );
    assert_eq!(Origin::parse("stocks").unwrap().qualifier(), "STOCKS");
    assert_eq!(Origin::parse("chain:").unwrap_err().code(), "bad_request");
    assert_eq!(Origin::parse("other").unwrap_err().code(), "bad_request");
}
