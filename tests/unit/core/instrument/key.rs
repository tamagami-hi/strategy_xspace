use crate::archive::chain::columns::Side;
use crate::exchange;
use crate::instrument::{Exchange, InstrumentKey, KeyError, Kind, OptionSide, Symbol};
use std::mem::size_of;
use time::Date;
use time::macros::date;

const EXPIRY: Date = date!(2026 - 11 - 27);

fn key(
    kind: Kind,
    exchange: Exchange,
    expiry: Option<Date>,
    strike_paise: i64,
    side: OptionSide,
) -> Result<InstrumentKey, KeyError> {
    InstrumentKey::new(kind, exchange, "NIFTY", expiry, strike_paise, side)
}

fn malformed(field: &'static str) -> Result<InstrumentKey, KeyError> {
    Err(KeyError::Malformed { field })
}

fn out_of_range(field: &'static str) -> Result<InstrumentKey, KeyError> {
    Err(KeyError::OutOfRange { field })
}

#[test]
fn an_instrument_key_is_at_most_24_bytes() {
    assert!(
        size_of::<InstrumentKey>() <= 24,
        "{}",
        size_of::<InstrumentKey>()
    );
    assert_eq!(size_of::<Symbol>(), 15);
}

#[test]
fn keys_sort_by_kind_exchange_name_expiry_strike_and_side() {
    let texts = [
        "IDX:NSE:NIFTY",
        "IDX:NSE:NIFTYNXT50",
        "IDX:BSE:BANKEX",
        "EQ:NSE:INFY",
        "EQ:BSE:INFY",
        "FUT:NFO:NIFTY:2026-11-27",
        "FUT:BFO:BANKEX:2026-11-27",
        "OPT:NFO:NIFTY:2026-11-03:2420000:PE",
        "OPT:NFO:NIFTY:2026-11-27:99000:CE",
        "OPT:NFO:NIFTY:2026-11-27:99000:PE",
        "OPT:NFO:NIFTY:2026-11-27:100000:CE",
        "OPT:BFO:SENSEX:2026-11-27:100000:CE",
        "SFUT:NFO:INFY:2026-11-26",
        "SOPT:NFO:INFY:2026-11-26:150000:CE",
    ];
    let keys: Vec<InstrumentKey> = texts
        .iter()
        .map(|text| InstrumentKey::parse(text).unwrap())
        .collect();
    let mut sorted: Vec<InstrumentKey> = keys.iter().rev().copied().collect();
    sorted.sort();
    assert_eq!(sorted, keys);
    assert!(OptionSide::None < OptionSide::Ce && OptionSide::Ce < OptionSide::Pe);
    assert!(Exchange::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(Kind::ALL.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn each_kind_refuses_the_fields_it_does_not_have() {
    use Exchange::{Bfo, Bse, Nfo, Nse};
    use OptionSide::{Ce, None as Neither, Pe};
    for kind in [Kind::Idx, Kind::Eq] {
        assert!(key(kind, Nse, None, 0, Neither).is_ok(), "{kind:?}");
        assert!(key(kind, Bse, None, 0, Neither).is_ok(), "{kind:?}");
        assert_eq!(key(kind, Nfo, None, 0, Neither), malformed("exchange"));
        assert_eq!(key(kind, Bfo, None, 0, Neither), malformed("exchange"));
        assert_eq!(
            key(kind, Nse, Some(EXPIRY), 0, Neither),
            malformed("expiry")
        );
        assert_eq!(
            key(kind, Nse, None, 100, Neither),
            malformed("strike_paise")
        );
        assert_eq!(key(kind, Nse, None, 0, Ce), malformed("side"));
    }
    for kind in [Kind::Fut, Kind::Sfut] {
        assert!(key(kind, Nfo, Some(EXPIRY), 0, Neither).is_ok(), "{kind:?}");
        assert!(key(kind, Bfo, Some(EXPIRY), 0, Neither).is_ok(), "{kind:?}");
        assert_eq!(
            key(kind, Nse, Some(EXPIRY), 0, Neither),
            malformed("exchange")
        );
        assert_eq!(key(kind, Nfo, None, 0, Neither), malformed("expiry"));
        assert_eq!(
            key(kind, Nfo, Some(EXPIRY), 100, Neither),
            malformed("strike_paise")
        );
        assert_eq!(key(kind, Nfo, Some(EXPIRY), 0, Pe), malformed("side"));
    }
    for kind in [Kind::Opt, Kind::Sopt] {
        assert!(key(kind, Nfo, Some(EXPIRY), 100, Ce).is_ok(), "{kind:?}");
        assert!(key(kind, Bfo, Some(EXPIRY), 100, Pe).is_ok(), "{kind:?}");
        assert_eq!(key(kind, Bse, Some(EXPIRY), 100, Ce), malformed("exchange"));
        assert_eq!(key(kind, Nfo, None, 100, Ce), malformed("expiry"));
        assert_eq!(
            key(kind, Nfo, Some(EXPIRY), 100, Neither),
            malformed("side")
        );
    }
    assert_eq!(
        InstrumentKey::new(Kind::Eq, Nse, "", None, 0, Neither),
        malformed("name")
    );
}

#[test]
fn an_expiry_or_strike_past_its_width_is_out_of_range_naming_it() {
    use OptionSide::{Ce, None as Neither};
    let future = |expiry| key(Kind::Fut, Exchange::Nfo, Some(expiry), 0, Neither);
    let option = |strike| key(Kind::Opt, Exchange::Nfo, Some(EXPIRY), strike, Ce);
    assert_eq!(future(date!(1970 - 01 - 01)), out_of_range("expiry"));
    assert_eq!(future(date!(2149 - 06 - 07)), out_of_range("expiry"));
    assert_eq!(option(0), out_of_range("strike_paise"));
    assert_eq!(option(-100), out_of_range("strike_paise"));
    assert_eq!(option(4_294_967_296), out_of_range("strike_paise"));
    for expiry in [date!(1970 - 01 - 02), date!(2149 - 06 - 06)] {
        assert_eq!(future(expiry).unwrap().expiry(), Some(expiry));
    }
    assert_eq!(option(1).unwrap().strike_paise(), 1);
    assert_eq!(option(4_294_967_295).unwrap().strike_paise(), u32::MAX);
}

#[test]
fn the_classifier_refuses_an_index_kind_on_a_stock_and_a_stock_kind_on_an_index() {
    let refused = [
        (
            "OPT:NFO:RELIANCE:2026-11-27:100000:CE",
            "RELIANCE",
            Kind::Opt,
            false,
        ),
        (
            "SOPT:NFO:NIFTY:2026-11-27:2420000:PE",
            "NIFTY",
            Kind::Sopt,
            true,
        ),
        ("FUT:NFO:INFY:2026-11-27", "INFY", Kind::Fut, false),
        ("SFUT:BFO:SENSEX:2026-11-27", "SENSEX", Kind::Sfut, true),
        ("EQ:NSE:NIFTY", "NIFTY", Kind::Eq, true),
    ];
    for (text, name, kind, index) in refused {
        let checked = InstrumentKey::parse(text).unwrap().check_kind();
        let wanted = KeyError::KindMismatch {
            name: Symbol::new(name).unwrap(),
            kind,
            index,
        };
        assert_eq!(checked, Err(wanted), "{text}");
        let error = checked.unwrap_err();
        assert_eq!(error.code(), "key_kind_mismatch");
        let message = error.to_string();
        assert!(message.starts_with("key_kind_mismatch"), "{message}");
        assert!(
            message.contains(name) && message.contains(kind.prefix()),
            "{message}"
        );
    }
    for text in [
        "IDX:NSE:INDIAVIX",
        "FUT:BFO:SENSEX:2026-11-27",
        "EQ:NSE:M&M",
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
        "SOPT:NFO:M&M:2026-12-29:350000:CE",
    ] {
        assert_eq!(
            InstrumentKey::parse(text).unwrap().check_kind(),
            Ok(()),
            "{text}"
        );
    }
}

#[test]
fn an_exchange_names_its_venue_and_a_chain_side_its_option_side() {
    for venue in exchange::Exchange::ALL {
        assert_eq!(Exchange::cash(venue).venue(), venue);
        assert_eq!(Exchange::derivatives(venue).venue(), venue);
        assert_eq!(
            Exchange::derivatives(venue).name(),
            venue.derivatives_segment()
        );
        assert_eq!(Exchange::cash(venue).name(), venue.name());
    }
    assert_eq!(OptionSide::from(Side::Call), OptionSide::Ce);
    assert_eq!(OptionSide::from(Side::Put), OptionSide::Pe);
    let key = InstrumentKey::parse("SFUT:BFO:INFY:2026-11-26").unwrap();
    assert_eq!(key.venue(), exchange::Exchange::Bse);
    assert_eq!(format!("{key:?}"), "SFUT:BFO:INFY:2026-11-26");
}
