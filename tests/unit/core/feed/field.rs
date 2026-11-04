use super::*;
use crate::archive::chain::columns::PriceField;
use crate::archive::chain::columns::Side;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::registry::key::Index;
use time::macros::date;

fn nifty() -> Index {
    Index::classified(Underlying::from_name("NIFTY").unwrap()).unwrap()
}

fn chain() -> Origin {
    Origin::Chain(nifty().underlying)
}

#[test]
fn each_kind_of_instrument_answers_the_fields_of_the_plans_table() {
    let option = Key::IndexOption {
        index: nifty(),
        expiry: date!(2026 - 11 - 03),
        strike_paise: 2_420_000,
        side: Side::Call,
    };
    assert_eq!(
        Field::parse("ltp", &option, chain()),
        Ok(Field::Column(Column::Price(PriceField::Ltp)))
    );
    let spot = Key::IndexSpot(nifty());
    assert_eq!(
        Field::parse("spot_price", &spot, chain()),
        Ok(Field::SpotPrice)
    );
    assert_eq!(Field::parse("vix", &Key::IndiaVix, chain()), Ok(Field::Vix));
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
    let option = Key::IndexOption {
        index: nifty(),
        expiry: date!(2026 - 11 - 03),
        strike_paise: 2_420_000,
        side: Side::Call,
    };
    let spot = Key::IndexSpot(nifty());
    for (text, key, origin) in [
        ("depth", &option, chain()),
        ("spot_price", &option, chain()),
        ("ltp", &spot, chain()),
        ("oi", &Key::IndiaVix, chain()),
        ("nothing", &option, chain()),
    ] {
        let error = Field::parse(text, key, origin).unwrap_err();
        assert_eq!(error.code(), "unknown_field", "{text}");
    }
}
