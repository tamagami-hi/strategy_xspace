use super::*;

fn counted(count: u64, tail: &[u8]) -> Vec<u8> {
    let mut bytes = count.to_le_bytes().to_vec();
    bytes.extend_from_slice(tail);
    bytes
}

#[test]
fn each_primitive_reads_little_endian() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&0x0102_0304u32.to_le_bytes());
    bytes.extend_from_slice(&0x0102_0304_0506_0708u64.to_le_bytes());
    bytes.extend_from_slice(&(-2_456_705i64).to_le_bytes());
    bytes.extend_from_slice(&0.052603f64.to_le_bytes());
    bytes.extend_from_slice(&counted(5, b"NIFTY"));
    let mut wire = Wire::new(&bytes);
    assert_eq!(wire.u32(), Ok(0x0102_0304));
    assert_eq!(wire.u64(), Ok(0x0102_0304_0506_0708));
    assert_eq!(wire.i64(), Ok(-2_456_705));
    assert_eq!(wire.f64().map(f64::to_bits), Ok(0.052603f64.to_bits()));
    assert_eq!(wire.string(), Ok("NIFTY"));
    assert_eq!(wire.remaining(), 0);
    assert_eq!(wire.position(), bytes.len());
}

#[test]
fn the_registry_s_small_integers_and_id_lists_read_little_endian() {
    let mut bytes = vec![0xFE];
    bytes.extend_from_slice(&0x0102u16.to_le_bytes());
    let mut ids = 3u64.to_le_bytes().to_vec();
    for id in [1u32, 72, 0x0102_0304] {
        ids.extend_from_slice(&id.to_le_bytes());
    }
    bytes.extend_from_slice(&ids);
    bytes.extend_from_slice(&counted(0, &[]));
    let mut wire = Wire::new(&bytes);
    assert_eq!(wire.u8(), Ok(0xFE));
    assert_eq!(wire.u16(), Ok(0x0102));
    assert_eq!(wire.u32s(), Ok(vec![1, 72, 0x0102_0304]));
    assert_eq!(wire.u32s(), Ok(Vec::new()));
    assert_eq!(wire.remaining(), 0);
    assert_eq!(Wire::new(&[]).u8(), Err(WireError::Short));
    assert_eq!(Wire::new(&[1]).u16(), Err(WireError::Short));
}

#[test]
fn an_id_list_count_beyond_the_bytes_left_is_short_before_anything_is_read() {
    for count in [1u64 << 62, u64::MAX, 3] {
        let bytes = counted(count, &[0u8; 8]);
        let mut wire = Wire::new(&bytes);
        assert_eq!(wire.u32s(), Err(WireError::Short), "{count}");
        assert_eq!(wire.position(), 0, "{count}");
    }
}

#[test]
fn a_read_past_the_payload_is_short_and_moves_nothing() {
    let bytes = [1u8, 2, 3];
    let mut wire = Wire::new(&bytes);
    assert_eq!(wire.u32(), Err(WireError::Short));
    assert_eq!(wire.position(), 0);
    let mut wire = Wire::new(&bytes[..2]);
    assert_eq!(wire.u64(), Err(WireError::Short));
    assert_eq!(wire.i64(), Err(WireError::Short));
    assert_eq!(wire.f64(), Err(WireError::Short));
    assert_eq!(wire.string(), Err(WireError::Short));
}

#[test]
fn a_string_that_is_not_utf8_is_refused() {
    let bytes = counted(2, &[0xC3, 0x28]);
    assert_eq!(Wire::new(&bytes).string(), Err(WireError::NotUtf8));
}

#[test]
fn a_string_longer_than_the_bytes_left_is_short() {
    let bytes = counted(6, b"NIFTY");
    assert_eq!(Wire::new(&bytes).string(), Err(WireError::Short));
}

#[test]
fn a_vector_gives_its_elements() {
    let mut tail = Vec::new();
    for value in [2_450_000i64, -5, 0] {
        tail.extend_from_slice(&value.to_le_bytes());
    }
    let bytes = counted(3, &tail);
    let vector = Wire::new(&bytes).vector().unwrap();
    assert_eq!(vector.len(), 3);
    assert!(!vector.is_empty());
    assert_eq!(
        (0..3).map(|i| vector.i64(i)).collect::<Vec<_>>(),
        [2_450_000, -5, 0]
    );
    assert_eq!(vector.u64(1), (-5i64).cast_unsigned());
    let empty = counted(0, &[]);
    assert!(Wire::new(&empty).vector().unwrap().is_empty());
}

#[test]
fn a_vector_count_beyond_the_bytes_left_is_short_before_anything_is_read() {
    for count in [1u64 << 61, u64::MAX, (1u64 << 61) + 1, 3] {
        let bytes = counted(count, &[0u8; 16]);
        let mut wire = Wire::new(&bytes);
        assert_eq!(
            wire.vector().map(|v| v.len()),
            Err(WireError::Short),
            "{count}"
        );
    }
}
#[test]
fn a_skipped_vector_of_either_width_gives_its_count_and_moves_past_it() {
    let mut bytes = counted(2, &[7u8; 16]);
    bytes.extend_from_slice(&counted(3, &[9u8; 12]));
    bytes.push(0xAA);
    let mut wire = Wire::new(&bytes);
    assert_eq!(wire.skip_vector(WORD), Ok(2));
    assert_eq!(wire.position(), 24);
    assert_eq!(wire.skip_vector(4), Ok(3));
    assert_eq!(wire.remaining(), 1);
    assert_eq!(wire.u8(), Ok(0xAA));
    for count in [3u64, 1 << 62, u64::MAX] {
        let bytes = counted(count, &[0u8; 8]);
        let mut wire = Wire::new(&bytes);
        assert_eq!(wire.skip_vector(4), Err(WireError::Short), "{count}");
        assert_eq!(wire.position(), 0, "{count}");
    }
}
