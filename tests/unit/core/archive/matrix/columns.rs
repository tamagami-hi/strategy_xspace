use super::*;
use crate::archive::matrix::support::{
    DEPTH_NAMES, LEG_NAMES, PRICE_NAMES, QUANTITY_NAMES, matrix,
};

#[test]
fn the_scalar_columns_are_in_tickvault_s_wire_order() {
    let listed = matrix()["instr_scalar_columns"].as_array().unwrap();
    assert_eq!(listed.len(), SCALAR_COLUMNS);
    for (index, column) in listed.iter().enumerate() {
        let name = column["name"].as_str().unwrap();
        let price = PRICE_NAMES.iter().find(|(n, _)| *n == name);
        let quantity = QUANTITY_NAMES.iter().find(|(n, _)| *n == name);
        match (price, quantity) {
            (Some((_, field)), None) => assert_eq!(field.wire_index(), index, "{name}"),
            (None, Some((_, field))) => assert_eq!(field.wire_index(), index, "{name}"),
            _ => panic!("{name} is not one column"),
        }
        assert_eq!(
            column["is_price"].as_bool(),
            Some(price.is_some()),
            "{name}"
        );
    }
    assert_eq!(
        MatrixPrice::ALL.len() + MatrixQuantity::ALL.len(),
        SCALAR_COLUMNS
    );
}

#[test]
fn the_depth_columns_are_in_tickvault_s_wire_order_with_their_widths() {
    assert_eq!(matrix()["depth_levels"].as_u64(), Some(DEPTH_LEVELS as u64));
    let listed = matrix()["depth_level_columns"].as_array().unwrap();
    assert_eq!(listed.len(), DEPTH_COLUMN_BYTES.len());
    for (index, column) in listed.iter().enumerate() {
        let name = column["name"].as_str().unwrap();
        let (_, side, field) = DEPTH_NAMES.iter().find(|(n, _, _)| *n == name).unwrap();
        assert_eq!(field.wire_index(*side), index, "{name}");
        assert_eq!(
            column["bytes"].as_u64(),
            Some(DEPTH_COLUMN_BYTES[index] as u64)
        );
        assert_eq!(
            column["is_price"].as_bool(),
            Some(*field == DepthField::Price)
        );
    }
    assert_eq!(
        BookSide::ALL.len() * DepthField::ALL.len(),
        DEPTH_COLUMN_BYTES.len()
    );
}

#[test]
fn the_legs_are_spot_then_three_futures_in_order() {
    for (index, (_, leg)) in LEG_NAMES.iter().enumerate() {
        assert_eq!(leg.wire_index(), index);
        assert_eq!(leg.future_slot(), index.checked_sub(1));
        assert_eq!(Leg::ALL[index], *leg);
    }
    assert_eq!(LEGS, Leg::ALL.len());
}
