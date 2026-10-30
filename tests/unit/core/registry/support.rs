pub fn bitwise_crc32c(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub fn framed(kind_and_payload: &[u8]) -> Vec<u8> {
    let mut record = (kind_and_payload.len() as u32).to_le_bytes().to_vec();
    record.extend_from_slice(kind_and_payload);
    record.extend_from_slice(&bitwise_crc32c(kind_and_payload).to_le_bytes());
    record
}

pub fn nifty_spot_body() -> Vec<u8> {
    [
        &[1][..],
        &[1, 0, 0, 0],
        &[13, 0, 0, 0, 0, 0, 0, 0],
        b"IDX:NSE:NIFTY",
        &[3, 0, 0, 0, 0, 0, 0, 0],
        b"NSE",
        &[5, 0, 0, 0, 0, 0, 0, 0],
        b"NIFTY",
        &[0, 0, 0, 0, 0, 0, 0, 0],
        &[0, 0, 0, 0, 0, 0, 0, 0],
        &[0],
        &[1],
    ]
    .concat()
}

pub fn nifty_spot_record() -> Vec<u8> {
    let body = nifty_spot_body();
    let mut record = vec![68, 0, 0, 0];
    record.extend_from_slice(&body);
    record.extend_from_slice(&bitwise_crc32c(&body).to_le_bytes());
    record
}
