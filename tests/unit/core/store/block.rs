use super::*;
use crate::store::codec::Codec;
use crate::store::layout::{Layout, Orientation};

const LIMIT: usize = 4096;
const PRICES: [Option<i64>; 6] = [
    Some(101),
    None,
    Some(-9),
    Some(i64::MAX),
    Some(0),
    Some(i64::MIN),
];
const QUANTITIES: [Option<u64>; 6] = [Some(0), None, Some(u64::MAX), Some(1 << 63), Some(17), None];

fn layout(orientation: Orientation) -> Layout {
    Layout::new(1024, 3, 2, orientation, LIMIT).unwrap()
}

#[test]
fn signed_prices_remain_exact_and_price_zero_remains_unknown() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let block = Block::prices(layout(orientation), &PRICES).unwrap();
        for (index, expected) in PRICES.into_iter().enumerate() {
            assert_eq!(
                block.price((index / 3) as u32, (index % 3) as u32).unwrap(),
                expected.filter(|price| *price != 0)
            );
        }
    }
}

#[test]
fn full_unsigned_quantities_and_known_zero_are_not_clipped_or_filled() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let block = Block::quantities(layout(orientation), &QUANTITIES).unwrap();
        for (index, expected) in QUANTITIES.into_iter().enumerate() {
            assert_eq!(
                block
                    .quantity((index / 3) as u32, (index % 3) as u32)
                    .unwrap(),
                expected
            );
        }
    }
}

#[test]
fn raw_masks_and_words_equal_hand_specified_layouts() {
    for (orientation, mask, physical) in [
        (
            Orientation::SecurityMajor,
            0x1d,
            [0, 0, u64::MAX, 1 << 63, 17, 0],
        ),
        (
            Orientation::SecondMajor,
            0x1b,
            [0, 1 << 63, 0, 17, u64::MAX, 0],
        ),
    ] {
        let block = Block::quantities(layout(orientation), &QUANTITIES).unwrap();
        let mut expected = vec![mask];
        for value in physical {
            expected.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(block.raw(), expected);
    }
}

#[test]
fn mismatched_cell_counts_are_refused_without_repair() {
    assert!(Block::prices(layout(Orientation::SecurityMajor), &PRICES[..5]).is_err());
    assert!(Block::quantities(layout(Orientation::SecondMajor), &[Some(0); 7]).is_err());
}

#[test]
fn wrong_typed_reader_and_out_of_range_cells_are_refused() {
    let prices = Block::prices(layout(Orientation::SecurityMajor), &PRICES).unwrap();
    let quantities = Block::quantities(layout(Orientation::SecondMajor), &QUANTITIES).unwrap();
    assert!(prices.quantity(0, 0).is_err());
    assert!(quantities.price(0, 0).is_err());
    assert!(prices.price(2, 0).is_err());
    assert!(quantities.quantity(0, 3).is_err());
}

#[test]
fn repeated_encoding_is_deterministic_for_every_explicit_candidate() {
    for capacity in [1024, 3600] {
        for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
            let shape = Layout::new(capacity, 3, 2, orientation, LIMIT).unwrap();
            for codec in [Codec::Lz4, Codec::ZstdLevel1] {
                let first = Block::prices(shape, &PRICES)
                    .unwrap()
                    .encode(codec, LIMIT)
                    .unwrap();
                assert!(!first.is_empty());
                assert_eq!(
                    first,
                    Block::prices(shape, &PRICES)
                        .unwrap()
                        .encode(codec, LIMIT)
                        .unwrap()
                );
            }
        }
    }
}

#[test]
fn explicit_limits_bound_raw_and_compressed_buffers() {
    let block = Block::prices(layout(Orientation::SecurityMajor), &PRICES).unwrap();
    for codec in [Codec::Lz4, Codec::ZstdLevel1] {
        assert!(block.encode(codec, 49).is_err());
        assert!(block.encode(codec, 96 * 1024 * 1024 + 1).is_err());
        let bytes = block.encode(codec, LIMIT).unwrap();
        assert!(Block::decode(&bytes, bytes.len() + 48).is_err());
    }
}

#[test]
fn a_lane_reads_each_second_as_the_cell_reader_does_in_either_orientation() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let prices = Block::prices(layout(orientation), &PRICES).unwrap();
        let quantities = Block::quantities(layout(orientation), &QUANTITIES).unwrap();
        for security in 0..2u32 {
            let priced = prices.lane(Kind::Price, security).unwrap();
            let counted = quantities.lane(Kind::Quantity, security).unwrap();
            for second in 0..3u32 {
                let index = (security * 3 + second) as usize;
                let price = PRICES[index].filter(|price| *price != 0);
                assert_eq!(priced.price(second), price);
                assert_eq!(counted.quantity(second), QUANTITIES[index]);
                assert!(priced.check(second).is_ok());
            }
            assert!(priced.check(3).is_err());
        }
        assert!(prices.lane(Kind::Quantity, 0).is_err());
        assert!(quantities.lane(Kind::Price, 0).is_err());
        assert!(prices.lane(Kind::Price, 2).is_err());
    }
}

#[test]
#[should_panic(expected = "outside a block of 3 seconds")]
fn a_lane_never_reads_past_its_security_into_the_next() {
    let prices = Block::prices(layout(Orientation::SecurityMajor), &PRICES).unwrap();
    prices.lane(Kind::Price, 0).unwrap().price(3);
}
