use crate::store::block::Block;
use crate::store::codec::Codec;
use crate::store::layout::{Layout, Orientation};

const LIMIT: usize = 4096;

fn fixtures() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../fixtures/store/blocks.json")).unwrap()
}

fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn golden() -> Vec<u8> {
    hex(fixtures()["cases"][0]["envelope_hex"].as_str().unwrap())
}

fn reference_crc(bytes: &[u8]) -> u32 {
    let mut value = u32::MAX;
    for byte in bytes {
        value ^= u32::from(*byte);
        for _ in 0..8 {
            value = (value >> 1) ^ if value & 1 == 1 { 0x82f63b78 } else { 0 };
        }
    }
    value ^ u32::MAX
}

fn reseal(bytes: &mut [u8]) {
    let crc = reference_crc(&bytes[..40]);
    bytes[40..44].copy_from_slice(&crc.to_le_bytes());
}

fn literal(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0xf0];
    let mut extra = raw.len() - 15;
    while extra >= 255 {
        out.push(255);
        extra -= 255;
    }
    out.push(extra as u8);
    out.extend_from_slice(raw);
    out
}

fn with_raw(raw: &[u8]) -> Vec<u8> {
    let mut bytes = golden()[..44].to_vec();
    let payload = literal(raw);
    bytes[28..32].copy_from_slice(&(raw.len() as u32).to_le_bytes());
    bytes[32..36].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes[36..40].copy_from_slice(&reference_crc(raw).to_le_bytes());
    reseal(&mut bytes);
    bytes.extend_from_slice(&payload);
    bytes
}

fn reference_lz4(bytes: &[u8]) -> Vec<u8> {
    let mut input = bytes.iter().copied();
    let mut output = Vec::new();
    while let Some(token) = input.next() {
        let mut literals = usize::from(token >> 4);
        if literals == 15 {
            loop {
                let length = input.next().unwrap();
                literals += usize::from(length);
                if length != 255 {
                    break;
                }
            }
        }
        output.extend(input.by_ref().take(literals));
        let Some(low) = input.next() else {
            break;
        };
        let distance = usize::from(low) + 256 * usize::from(input.next().unwrap());
        let mut length = usize::from(token & 15) + 4;
        if token & 15 == 15 {
            loop {
                let extra = input.next().unwrap();
                length += usize::from(extra);
                if extra != 255 {
                    break;
                }
            }
        }
        for _ in 0..length {
            output.push(output[output.len() - distance]);
        }
    }
    output
}

#[test]
fn decodes_all_native_reference_goldens_to_frozen_words_and_masks() {
    let document = fixtures();
    for case in document["cases"].as_array().unwrap() {
        let bytes = hex(case["envelope_hex"].as_str().unwrap());
        let result = Block::decode(&bytes, LIMIT);
        assert!(result.is_ok());
        let block = result.unwrap();
        assert_eq!(block.raw(), hex(case["raw_hex"].as_str().unwrap()));
        assert_eq!(
            block.layout().capacity(),
            case["capacity"].as_u64().unwrap() as u32
        );
        for (index, expected) in document[if case["kind"] == 1 {
            "prices"
        } else {
            "quantities"
        }]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        {
            if case["kind"] == 1 {
                assert_eq!(
                    block.price((index / 3) as u32, (index % 3) as u32).unwrap(),
                    expected.as_i64()
                );
            } else {
                assert_eq!(
                    block
                        .quantity((index / 3) as u32, (index % 3) as u32)
                        .unwrap(),
                    expected.as_u64()
                );
            }
        }
    }
}

#[test]
fn encoded_envelope_offsets_and_payload_match_independent_decoders() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let shape = Layout::new(3600, 3, 2, orientation, LIMIT).unwrap();
        let block = Block::quantities(
            shape,
            &[Some(0), None, Some(u64::MAX), Some(1 << 63), Some(17), None],
        )
        .unwrap();
        for codec in [Codec::Lz4, Codec::ZstdLevel1] {
            let bytes = block.encode(codec, LIMIT).unwrap();
            assert!(bytes.len() > 44);
            assert_eq!(&bytes[..10], b"SSPXBLK\0\x01\x00");
            assert_eq!(bytes[10], if codec == Codec::Lz4 { 1 } else { 2 });
            assert_eq!(
                bytes[11],
                if orientation == Orientation::SecurityMajor {
                    1
                } else {
                    2
                }
            );
            assert_eq!(&bytes[12..16], &[2, 0, 0, 0]);
            assert_eq!(
                &bytes[16..32],
                &[0x10, 0x0e, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 49, 0, 0, 0]
            );
            assert_eq!(
                u32::from_le_bytes(bytes[32..36].try_into().unwrap()) as usize,
                bytes.len() - 44
            );
            assert_eq!(
                u32::from_le_bytes(bytes[36..40].try_into().unwrap()),
                reference_crc(block.raw())
            );
            assert_eq!(
                u32::from_le_bytes(bytes[40..44].try_into().unwrap()),
                reference_crc(&bytes[..40])
            );
            let raw = match codec {
                Codec::Lz4 => reference_lz4(&bytes[44..]),
                Codec::ZstdLevel1 => zstd::stream::decode_all(&bytes[44..]).unwrap(),
            };
            assert_eq!(raw, block.raw());
        }
    }
}

#[test]
fn every_truncated_envelope_is_refused() {
    for case in fixtures()["cases"].as_array().unwrap() {
        let bytes = hex(case["envelope_hex"].as_str().unwrap());
        for end in 0..bytes.len() {
            assert!(Block::decode(&bytes[..end], LIMIT).is_err(), "prefix {end}");
        }
    }
}

#[test]
fn trailing_envelope_bytes_are_refused() {
    let mut bytes = golden();
    bytes.push(0);
    assert!(Block::decode(&bytes, LIMIT).is_err());
}

#[test]
fn version_tags_reserved_bytes_and_dimensions_are_not_guessed() {
    for (at, value) in [
        (0, b'!'),
        (8, 2),
        (10, 3),
        (11, 3),
        (12, 3),
        (13, 1),
        (17, 0),
        (20, 0),
        (24, 0),
    ] {
        let mut bytes = golden();
        bytes[at] = value;
        reseal(&mut bytes);
        assert!(Block::decode(&bytes, LIMIT).is_err(), "header offset {at}");
    }
}

#[test]
fn declared_raw_and_compressed_lengths_cannot_force_an_allocation() {
    for offset in [28, 32] {
        let mut bytes = golden();
        bytes[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        reseal(&mut bytes);
        assert!(Block::decode(&bytes, LIMIT).is_err());
    }
}

#[test]
fn damaged_header_checksum_is_refused() {
    let mut bytes = golden();
    bytes[40] ^= 1;
    assert!(Block::decode(&bytes, LIMIT).is_err());
}

#[test]
fn damaged_raw_checksum_is_refused_even_with_a_valid_header() {
    let mut bytes = golden();
    bytes[36] ^= 1;
    reseal(&mut bytes);
    assert!(Block::decode(&bytes, LIMIT).is_err());
}

#[test]
fn corrupt_compressed_blocks_are_refused() {
    for case in fixtures()["cases"].as_array().unwrap() {
        let mut bytes = hex(case["envelope_hex"].as_str().unwrap());
        bytes[44] ^= 255;
        assert!(Block::decode(&bytes, LIMIT).is_err());
    }
}

#[test]
fn a_clear_validity_bit_with_a_nonzero_word_is_refused_not_repaired() {
    let mut raw = hex(fixtures()["cases"][0]["raw_hex"].as_str().unwrap());
    raw[9] = 1;
    assert!(Block::decode(&with_raw(&raw), LIMIT).is_err());
}

#[test]
fn nonzero_unused_mask_bits_are_refused() {
    let mut raw = hex(fixtures()["cases"][0]["raw_hex"].as_str().unwrap());
    raw[0] |= 0x80;
    assert!(Block::decode(&with_raw(&raw), LIMIT).is_err());
}

#[test]
fn a_known_zero_price_in_encoded_bytes_is_refused_not_repaired() {
    let mut raw = hex(fixtures()["cases"][0]["raw_hex"].as_str().unwrap());
    raw[1..9].fill(0);
    assert!(Block::decode(&with_raw(&raw), LIMIT).is_err());
}

#[test]
fn extra_zstd_frames_are_refused_even_with_correct_declared_lengths() {
    let document = fixtures();
    let mut bytes = hex(document["cases"][1]["envelope_hex"].as_str().unwrap());
    bytes.extend_from_slice(&zstd::bulk::compress(b"", 1).unwrap());
    let length = (bytes.len() - 44) as u32;
    bytes[32..36].copy_from_slice(&length.to_le_bytes());
    reseal(&mut bytes);
    assert!(Block::decode(&bytes, LIMIT).is_err());
}
