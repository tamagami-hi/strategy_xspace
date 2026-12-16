use super::*;
use crate::archive::support::fixtures;
use std::fs;

fn underlying(name: &str) -> Underlying {
    Underlying::from_name(name).unwrap()
}

fn key(text: &str) -> InstrumentKey {
    parse_address(text).unwrap()
}

#[test]
fn every_fixture_key_parses_as_an_address_and_prints_back() {
    let text = fs::read_to_string(fixtures().join("keys").join("fixture_keys.txt")).unwrap();
    let mut read = 0;
    for line in text.lines().filter(|line| !line.is_empty()) {
        assert_eq!(
            parse_address(line).map(|key| key.to_string()),
            Ok(line.to_string())
        );
        read += 1;
    }
    assert!(read > 1_000, "{read}");
}

#[test]
fn a_number_is_refused_as_a_malformed_key_that_says_a_key_is_wanted() {
    let error = parse_address("1042").unwrap_err();
    assert_eq!(error.code(), "key_malformed");
    assert_eq!(error.status(), 400);
    assert!(
        error.to_string().contains("a number is not a key"),
        "{error}"
    );
}

#[test]
fn an_index_kind_given_to_a_stock_is_refused_as_a_kind_mismatch() {
    let error = parse_address("OPT:NFO:RELIANCE:2026-11-27:250000:CE").unwrap_err();
    assert_eq!(error.code(), "key_kind_mismatch");
    assert_eq!(error.status(), 400);
    for text in [
        "BOND:NSE:X",
        "EQ:NSE:ABCDEFGHIJKLMNOP",
        "",
        "IDX:NSE:NIFTY,IDX:NSE:INDIAVIX",
    ] {
        assert_eq!(parse_address(text).unwrap_err().status(), 400, "{text}");
    }
}

#[test]
fn a_stock_option_parses_and_has_no_source_but_the_candle_files() {
    let option = key("SOPT:NFO:M&M:2026-12-29:350000:CE");
    assert_eq!(option.to_string(), "SOPT:NFO:M&M:2026-12-29:350000:CE");
    let error = Origin::of(&option, None).unwrap_err();
    assert_eq!(error.code(), "no_data");
    assert!(
        error.to_string().contains("only the candle files hold"),
        "{error}"
    );
}

#[test]
fn each_key_has_one_canonical_source_and_another_only_by_asking() {
    let spot = key("IDX:NSE:NIFTY");
    let vix = key("IDX:NSE:INDIAVIX");
    let nifty = Origin::Chain(underlying("NIFTY"));
    let fno = Origin::Matrix(MatrixKind::IndexFno);
    let stocks = Origin::Matrix(MatrixKind::Stocks);
    assert_eq!(Origin::of(&spot, None), Ok(nifty));
    assert_eq!(Origin::of(&spot, Some(fno)), Ok(fno));
    assert_eq!(Origin::of(&vix, None), Ok(nifty));
    let bank = Origin::Chain(underlying("BANKNIFTY"));
    assert_eq!(Origin::of(&vix, Some(bank)), Ok(bank));
    assert_eq!(
        Origin::of(&vix, Some(fno)).unwrap_err().code(),
        "bad_request"
    );
    let option = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    assert_eq!(Origin::of(&option, None), Ok(nifty));
    assert_eq!(Origin::of(&key("FUT:NFO:NIFTY:2026-11-24"), None), Ok(fno));
    for text in ["EQ:NSE:ABB", "SFUT:NFO:M&M:2026-11-24"] {
        assert_eq!(Origin::of(&key(text), None), Ok(stocks), "{text}");
    }
    let stock = key("EQ:NSE:ABB");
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
