use super::*;
use crate::archive::chain::columns::PriceField;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::feed::address::parse_address;

fn key(text: &str) -> InstrumentKey {
    parse_address(text).unwrap()
}

fn chain() -> Origin {
    Origin::Chain(Underlying::from_name("NIFTY").unwrap())
}

#[test]
fn each_kind_of_instrument_answers_the_fields_of_the_plans_table() {
    let option = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    assert_eq!(
        Field::parse("ltp", &option, chain()),
        Ok(Field::Column(Column::Price(PriceField::Ltp)))
    );
    let spot = key("IDX:NSE:NIFTY");
    assert_eq!(
        Field::parse("spot_price", &spot, chain()),
        Ok(Field::SpotPrice)
    );
    assert_eq!(
        Field::parse("vix", &key("IDX:NSE:INDIAVIX"), chain()),
        Ok(Field::Vix)
    );
    let matrix = Origin::Matrix(MatrixKind::IndexFno);
    assert_eq!(
        Field::parse("ltp", &spot, matrix),
        Ok(Field::Column(Column::Price(PriceField::Ltp)))
    );
    assert_eq!(Field::parse("depth", &spot, matrix), Ok(Field::Depth));
    assert_eq!(Field::Depth.name(), "depth");
}

#[test]
fn a_field_the_instrument_does_not_have_is_refused_not_answered_empty() {
    let option = key("OPT:NFO:NIFTY:2026-11-03:2420000:CE");
    let spot = key("IDX:NSE:NIFTY");
    for (text, key, origin) in [
        ("depth", &option, chain()),
        ("spot_price", &option, chain()),
        ("ltp", &spot, chain()),
        ("oi", &key("IDX:NSE:INDIAVIX"), chain()),
        ("nothing", &option, chain()),
    ] {
        let error = Field::parse(text, key, origin).unwrap_err();
        assert_eq!(error.code(), "unknown_field", "{text}");
    }
}
