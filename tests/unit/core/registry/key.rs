use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::support::named;
use crate::registry::handmade::index;
use time::macros::date;

fn parts<'a>(
    kind: u8,
    exchange: &'a str,
    symbol: &'a str,
    expiry: &'a str,
    strike_paise: i64,
    side: u8,
) -> KeyParts<'a> {
    KeyParts {
        exchange,
        symbol,
        expiry,
        strike_paise,
        side,
        kind,
    }
}

fn spelled(parts: &KeyParts<'_>) -> String {
    Key::from_parts(parts).unwrap().spelling()
}

fn refused(parts: &KeyParts<'_>) -> &'static str {
    Key::from_parts(parts).unwrap_err().kind()
}

#[test]
fn the_four_examples_of_section_2_are_spelled_from_their_parts() {
    assert_eq!(
        spelled(&parts(1, "NSE", "NIFTY", "", 0, 0)),
        "IDX:NSE:NIFTY"
    );
    assert_eq!(
        spelled(&parts(2, "NSE", "INDIAVIX", "", 0, 0)),
        "IDX:NSE:INDIAVIX"
    );
    assert_eq!(
        spelled(&parts(3, "NFO", "NIFTY", "2026-11-03", 2_420_000, 1)),
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE"
    );
    assert_eq!(
        spelled(&parts(3, "BFO", "SENSEX", "2026-10-29", 8_200_000, 2)),
        "OPT:BFO:SENSEX:2026-10-29:8200000:PE"
    );
    assert_eq!(Key::IndexSpot(index("NIFTY")).spelling(), "IDX:NSE:NIFTY");
    assert_eq!(Key::IndiaVix.spelling(), "IDX:NSE:INDIAVIX");
    let call = Key::IndexOption {
        index: index("NIFTY"),
        expiry: date!(2026 - 11 - 03),
        strike_paise: 2_420_000,
        side: Side::Call,
    };
    assert_eq!(call.spelling(), "OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    assert_eq!(
        Key::from_parts(&parts(3, "NFO", "NIFTY", "2026-11-03", 2_420_000, 1)),
        Ok(call)
    );
}

#[test]
fn the_bse_indices_spell_bse_and_bfo() {
    assert_eq!(
        spelled(&parts(1, "BSE", "SENSEX", "", 0, 0)),
        "IDX:BSE:SENSEX"
    );
    assert_eq!(
        spelled(&parts(1, "BSE", "BANKEX", "", 0, 0)),
        "IDX:BSE:BANKEX"
    );
    assert_eq!(
        spelled(&parts(3, "BFO", "BANKEX", "2026-11-24", 6_150_000, 2)),
        "OPT:BFO:BANKEX:2026-11-24:6150000:PE"
    );
}

#[test]
fn every_kind_of_key_is_spelled_from_the_classifier_s_row() {
    let expected = [
        ("BANKEX", "BSE", "BFO"),
        ("BANKNIFTY", "NSE", "NFO"),
        ("FINNIFTY", "NSE", "NFO"),
        ("MIDCPNIFTY", "NSE", "NFO"),
        ("NIFTY", "NSE", "NFO"),
        ("SENSEX", "BSE", "BFO"),
    ];
    for (name, exchange, segment) in expected {
        let index = Index::classified(named(name)).unwrap();
        assert_eq!(index.exchange.name(), exchange, "{name}");
        let spot = Key::IndexSpot(index);
        let option = Key::IndexOption {
            index,
            expiry: date!(2026 - 11 - 24),
            strike_paise: 5_000_000,
            side: Side::Put,
        };
        let future = Key::IndexFuture {
            index,
            expiry: date!(2026 - 11 - 24),
        };
        assert_eq!(spot.spelling(), format!("IDX:{exchange}:{name}"));
        assert_eq!(
            option.spelling(),
            format!("OPT:{segment}:{name}:2026-11-24:5000000:PE")
        );
        assert_eq!(
            future.spelling(),
            format!("FUT:{segment}:{name}:2026-11-24")
        );
        assert_eq!(
            (
                spot.exchange_code(),
                option.exchange_code(),
                future.exchange_code()
            ),
            (exchange, segment, segment)
        );
    }
    assert_eq!(Key::IndiaVix.exchange(), Exchange::Nse);
    assert_eq!(Key::IndiaVix.spelling(), "IDX:NSE:INDIAVIX");
    let stock = Key::Stock {
        symbol: "M&M".to_string(),
    };
    let stock_future = Key::StockFuture {
        symbol: "M&M".to_string(),
        expiry: date!(2026 - 11 - 24),
        exchange: crate::exchange::Exchange::Nse,
    };
    assert_eq!(stock.spelling(), "EQ:NSE:M&M");
    assert_eq!(stock_future.spelling(), "FUT:NFO:M&M:2026-11-24");
    assert_eq!(Index::classified(named("NIFTYNXT50")), None);
}

#[test]
fn a_key_of_an_index_the_classifier_has_no_row_for_reads_as_recorded() {
    let read =
        |given: KeyParts<'_>| Key::from_parts(&given).map(|key| (key.spelling(), key.exchange()));
    assert_eq!(
        read(parts(1, "NSE", "NIFTYNXT50", "", 0, 0)),
        Ok(("IDX:NSE:NIFTYNXT50".to_string(), Exchange::Nse))
    );
    assert_eq!(
        read(parts(3, "BFO", "NIFTYNXT50", "2026-11-26", 6_800_000, 1)),
        Ok((
            "OPT:BFO:NIFTYNXT50:2026-11-26:6800000:CE".to_string(),
            Exchange::Bse
        ))
    );
    assert_eq!(
        read(parts(4, "BFO", "NIFTY50", "2026-11-26", 0, 0)),
        Ok(("FUT:BFO:NIFTY50:2026-11-26".to_string(), Exchange::Bse))
    );
    let misspelled = Err(BadRecord::KeyParts(
        "the exchange is not one its kind of security is spelled with",
    ));
    assert_eq!(read(parts(1, "NFO", "NIFTYNXT50", "", 0, 0)), misspelled);
    assert_eq!(
        read(parts(3, "NSE", "NIFTYNXT50", "2026-11-26", 6_800_000, 1)),
        misspelled
    );
}

#[test]
fn a_key_whose_exchange_differs_from_its_classified_row_is_a_bad_record() {
    let differs =
        BadRecord::KeyParts("the exchange is not the one the classifier gives its underlying");
    for given in [
        parts(1, "BSE", "NIFTY", "", 0, 0),
        parts(1, "NSE", "SENSEX", "", 0, 0),
        parts(1, "NSE", "BANKEX", "", 0, 0),
        parts(2, "BSE", "INDIAVIX", "", 0, 0),
        parts(3, "NFO", "SENSEX", "2026-10-29", 8_200_000, 2),
        parts(3, "BFO", "NIFTY", "2026-11-03", 2_420_000, 1),
        parts(4, "BFO", "BANKNIFTY", "2026-11-24", 0, 0),
        parts(5, "BSE", "M&M", "", 0, 0),
        parts(6, "BFO", "M&M", "2026-11-24", 0, 0),
    ] {
        assert_eq!(Key::from_parts(&given), Err(differs.clone()), "{given:?}");
    }
}

#[test]
fn a_strike_is_written_in_paise_with_no_separator_or_leading_zero() {
    for (strike_paise, written) in [
        (5_000, "5000"),
        (2_420_000, "2420000"),
        (100_000_000, "100000000"),
    ] {
        let key = Key::from_parts(&parts(3, "NFO", "NIFTY", "2026-11-03", strike_paise, 1));
        assert_eq!(
            key.unwrap().spelling(),
            format!("OPT:NFO:NIFTY:2026-11-03:{written}:CE")
        );
    }
}

#[test]
fn every_kind_of_security_is_spelled_from_its_parts_and_gives_them_back() {
    let cases = [
        (
            parts(1, "NSE", "MIDCPNIFTY", "", 0, 0),
            "IDX:NSE:MIDCPNIFTY",
        ),
        (parts(2, "NSE", "INDIAVIX", "", 0, 0), "IDX:NSE:INDIAVIX"),
        (
            parts(3, "NFO", "FINNIFTY", "2026-11-25", 2_600_000, 2),
            "OPT:NFO:FINNIFTY:2026-11-25:2600000:PE",
        ),
        (
            parts(4, "NFO", "NIFTY", "2026-11-24", 0, 0),
            "FUT:NFO:NIFTY:2026-11-24",
        ),
        (parts(5, "NSE", "M&M", "", 0, 0), "EQ:NSE:M&M"),
        (
            parts(6, "NFO", "BAJAJ-AUTO", "2026-11-24", 0, 0),
            "FUT:NFO:BAJAJ-AUTO:2026-11-24",
        ),
    ];
    for (given, spelling) in cases {
        let key = Key::from_parts(&given).unwrap();
        assert_eq!(key.spelling(), spelling);
        assert_eq!(key.kind().code(), given.kind, "{spelling}");
        assert_eq!(key.exchange_code(), given.exchange, "{spelling}");
        assert_eq!(key.symbol(), given.symbol, "{spelling}");
        assert_eq!(
            key.expiry()
                .map(|expiry| expiry.to_string())
                .unwrap_or_default(),
            given.expiry,
            "{spelling}"
        );
        assert_eq!(key.strike_paise(), given.strike_paise, "{spelling}");
        assert_eq!(side_code(key.side()), given.side, "{spelling}");
    }
}

#[test]
fn the_seven_kinds_of_security_have_their_codes_and_names() {
    let found: Vec<(u8, &str)> = SecurityKind::ALL
        .into_iter()
        .map(|kind| (kind.code(), kind.name()))
        .collect();
    assert_eq!(
        found,
        [
            (1, "index_spot"),
            (2, "india_vix"),
            (3, "index_option"),
            (4, "index_future"),
            (5, "stock"),
            (6, "stock_future"),
            (7, "stock_option"),
        ]
    );
    for kind in SecurityKind::ALL {
        assert_eq!(SecurityKind::from_code(kind.code()), Some(kind));
    }
    assert_eq!(SecurityKind::from_code(0), None);
    assert_eq!(SecurityKind::from_code(8), None);
}

#[test]
fn an_index_key_on_the_wrong_exchange_is_refused() {
    assert_eq!(refused(&parts(1, "NFO", "NIFTY", "", 0, 0)), "key_parts");
    assert_eq!(refused(&parts(2, "NFO", "INDIAVIX", "", 0, 0)), "key_parts");
    assert_eq!(refused(&parts(1, "BSE", "NIFTY", "", 0, 0)), "key_parts");
    assert_eq!(refused(&parts(1, "NSE", "SENSEX", "", 0, 0)), "key_parts");
    assert_eq!(
        refused(&parts(3, "NSE", "NIFTY", "2026-11-03", 2_420_000, 1)),
        "key_parts"
    );
    assert_eq!(
        refused(&parts(3, "NFO", "SENSEX", "2026-10-29", 8_200_000, 2)),
        "key_parts"
    );
    assert_eq!(refused(&parts(5, "BSE", "M&M", "", 0, 0)), "key_parts");
    assert_eq!(
        refused(&parts(6, "BFO", "M&M", "2026-11-24", 0, 0)),
        "key_parts"
    );
}

#[test]
fn parts_that_do_not_fit_their_kind_are_refused() {
    let cases = [
        parts(1, "NSE", "NIFTY", "", 0, 1),
        parts(1, "NSE", "NIFTY", "", 5_000, 0),
        parts(1, "NSE", "NIFTY", "2026-11-03", 0, 0),
        parts(1, "NSE", "NIFTY-50", "", 0, 0),
        parts(1, "NSE", "nifty", "", 0, 0),
        parts(3, "NFO", "", "2026-11-03", 2_420_000, 1),
        parts(2, "NSE", "VIX", "", 0, 0),
        parts(3, "NFO", "NIFTY", "2026-11-03", 0, 1),
        parts(3, "NFO", "NIFTY", "2026-11-03", -5_000, 1),
        parts(3, "NFO", "NIFTY", "2026-11-03", 2_420_000, 0),
        parts(3, "NFO", "NIFTY", "2026-11-03", 2_420_000, 3),
        parts(3, "NFO", "NIFTY", "", 2_420_000, 1),
        parts(3, "NFO", "NIFTY", "2026-11-3", 2_420_000, 1),
        parts(4, "NFO", "NIFTY", "2026-11-24", 0, 1),
        parts(4, "NFO", "NIFTY", "2026-11-24", 2_420_000, 0),
        parts(5, "NSE", "", "", 0, 0),
        parts(5, "NSE", "M:M", "", 0, 0),
        parts(5, "NSE", "M&M", "2026-11-24", 0, 0),
        parts(6, "NFO", "BAJAJ-AUTO", "", 0, 0),
        parts(0, "NSE", "NIFTY", "", 0, 0),
        parts(7, "NSE", "NIFTY", "", 0, 0),
    ];
    for given in cases {
        let found = Key::from_parts(&given);
        assert_eq!(
            found.as_ref().map_err(BadRecord::kind),
            Err("key_parts"),
            "{found:?}"
        );
    }
}

#[test]
fn a_stock_option_is_spelled_like_an_index_option_on_its_stock_and_stored_as_one() {
    let given = parts(7, "NFO", "RELIANCE", "2026-11-24", 250_000, 1);
    let key = Key::from_parts(&given).unwrap();
    assert_eq!(key.spelling(), "OPT:NFO:RELIANCE:2026-11-24:250000:CE");
    assert_eq!(
        key,
        Key::StockOption {
            symbol: "RELIANCE".to_string(),
            expiry: date!(2026 - 11 - 24),
            strike_paise: 250_000,
            side: Side::Call,
        }
    );
    assert_eq!(key.exchange(), Exchange::Nse);
    assert_eq!(
        (key.symbol(), key.strike_paise(), key.side()),
        ("RELIANCE", 250_000, Some(Side::Call))
    );
    assert_eq!(key.kind().stored_code(), SecurityKind::IndexOption.code());
    assert_eq!(SecurityKind::IndexOption.stored_code(), 3);
    assert_eq!(Key::parse(&key.spelling()), Some(key));
    let index = Key::parse("OPT:NFO:NIFTY:2026-11-03:2420000:PE").unwrap();
    assert_eq!(index.kind(), SecurityKind::IndexOption);
}

#[test]
fn a_stock_option_the_previous_release_could_not_read_is_refused() {
    let cases = [
        parts(7, "NFO", "M&M", "2026-11-24", 320_000, 1),
        parts(7, "NFO", "BAJAJ-AUTO", "2026-11-24", 900_000, 2),
        parts(7, "BFO", "RELIANCE", "2026-11-24", 250_000, 1),
        parts(7, "NSE", "RELIANCE", "2026-11-24", 250_000, 1),
        parts(7, "NFO", "RELIANCE", "", 250_000, 1),
        parts(7, "NFO", "RELIANCE", "2026-11-24", 0, 1),
        parts(7, "NFO", "RELIANCE", "2026-11-24", 250_000, 0),
    ];
    for given in cases {
        assert_eq!(refused(&given), "key_parts", "{given:?}");
    }
    assert!(is_stock_option_symbol("RELIANCE"));
    assert!(is_stock_option_symbol("M2M"));
    assert!(!is_stock_option_symbol("M&M"));
    assert!(!is_stock_option_symbol("BAJAJ-AUTO"));
}
