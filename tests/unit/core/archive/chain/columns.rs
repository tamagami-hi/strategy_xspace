use super::*;
use crate::archive::support::manifest;

#[test]
fn the_wire_order_and_its_price_split_are_tickvaults() {
    let written: Vec<(String, bool)> = manifest()["raw_block_columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_string(),
                c["is_price"].as_bool().unwrap(),
            )
        })
        .collect();
    let read: Vec<(String, bool)> = WIRE_ORDER
        .iter()
        .map(|c| (c.name().to_string(), c.is_price()))
        .collect();
    assert_eq!(read, written);
    assert_eq!(WIRE_ORDER.len(), COLUMNS_PER_SIDE);
}

#[test]
fn each_field_knows_its_place_on_the_wire() {
    for (index, column) in WIRE_ORDER.iter().enumerate() {
        assert_eq!(column.wire_index(), index);
    }
    let prices: Vec<_> = PriceField::ALL
        .iter()
        .map(|f| Column::Price(*f).name())
        .collect();
    assert_eq!(
        prices,
        [
            "ltp",
            "bid",
            "ask",
            "ohlc_open",
            "ohlc_high",
            "ohlc_low",
            "ohlc_close"
        ]
    );
    let quantities: Vec<_> = QuantityField::ALL
        .iter()
        .map(|f| Column::Quantity(*f).name())
        .collect();
    assert_eq!(
        quantities,
        [
            "oi",
            "volume",
            "buy_quantity",
            "sell_quantity",
            "bid_qty",
            "ask_qty",
            "oi_day_high",
            "oi_day_low"
        ]
    );
    let price_places: Vec<_> = PriceField::ALL.iter().map(|f| f.wire_index()).collect();
    assert!(price_places.windows(2).all(|pair| pair[0] < pair[1]));
}
