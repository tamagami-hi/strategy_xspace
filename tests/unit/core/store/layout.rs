use super::*;

const LIMIT: usize = 4096;

#[test]
fn both_candidate_lengths_and_orientations_have_exact_offsets() {
    for capacity in [1024, 3600] {
        for (orientation, positions) in [
            (Orientation::SecurityMajor, [1, 9, 17, 25, 33, 41]),
            (Orientation::SecondMajor, [1, 17, 33, 9, 25, 41]),
        ] {
            let layout = Layout::new(capacity, 3, 2, orientation, LIMIT).unwrap();
            assert_eq!(layout.raw_len(), 49);
            assert_eq!(layout.mask_len(), 1);
            assert_eq!(layout.capacity(), capacity);
            assert_eq!(layout.seconds(), 3);
            assert_eq!(layout.securities(), 2);
            assert_eq!(layout.orientation(), orientation);
            for (index, offset) in positions.into_iter().enumerate() {
                assert_eq!(
                    layout
                        .value_offset((index / 3) as u32, (index % 3) as u32)
                        .unwrap(),
                    offset
                );
            }
        }
    }
}

#[test]
fn no_third_candidate_or_empty_or_overlong_block_is_accepted() {
    for (capacity, seconds, securities) in [(60, 3, 2), (1024, 0, 2), (1024, 1025, 2), (3600, 3, 0)]
    {
        assert!(
            Layout::new(
                capacity,
                seconds,
                securities,
                Orientation::SecurityMajor,
                LIMIT
            )
            .is_err()
        );
    }
}

#[test]
fn huge_dimensions_and_explicit_byte_limit_are_refused_before_allocation() {
    assert!(Layout::new(3600, 3600, u32::MAX, Orientation::SecondMajor, LIMIT).is_err());
    assert!(Layout::new(1024, 3, 2, Orientation::SecurityMajor, 48).is_err());
    assert!(Layout::new(1024, 3, 2, Orientation::SecurityMajor, 96 * 1024 * 1024 + 1).is_err());
}

#[test]
fn offsets_never_wrap_or_address_another_security_or_second() {
    let layout = Layout::new(1024, 3, 2, Orientation::SecondMajor, LIMIT).unwrap();
    assert!(layout.value_offset(2, 0).is_err());
    assert!(layout.value_offset(0, 3).is_err());
    assert!(layout.value_offset(u32::MAX, u32::MAX).is_err());
}

#[test]
fn masks_cross_byte_boundaries_without_padding_cells() {
    let layout = Layout::new(3600, 9, 1, Orientation::SecurityMajor, LIMIT).unwrap();
    assert_eq!(layout.mask_len(), 2);
    assert_eq!(layout.raw_len(), 74);
    assert_eq!(layout.value_offset(0, 8).unwrap(), 66);
}

#[test]
fn full_candidate_blocks_and_short_tails_are_representable() {
    for capacity in [1024, 3600] {
        let layout = Layout::new(capacity, capacity, 1, Orientation::SecondMajor, 40000).unwrap();
        assert_eq!(
            layout.raw_len(),
            capacity as usize * 8 + (capacity as usize).div_ceil(8)
        );
    }
}
