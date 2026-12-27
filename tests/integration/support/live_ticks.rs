fn packet(length: usize, words: &[(usize, u32)]) -> Vec<u8> {
    let mut packet = vec![0; length];
    for (at, word) in words {
        packet[*at..at + 4].copy_from_slice(&word.to_be_bytes());
    }
    packet
}

pub fn index(token: u32, last: u32, close: u32, at: u32) -> Vec<u8> {
    let others = [(8, last + 900), (12, last / 2), (16, last / 3)];
    let mut words = vec![(0, token), (4, last), (20, close), (28, at)];
    words.extend(others);
    packet(32, &words)
}

pub fn leg(token: u32, last: u32, volume: u32, at: u32) -> Vec<u8> {
    let words = [
        (0, token),
        (4, last),
        (8, 75),
        (12, last + 1),
        (16, volume),
        (20, 11),
        (24, 12),
        (40, 13),
        (44, at - at.min(9)),
        (48, 14),
        (60, at),
        (64, 15),
        (68, last / 2),
    ];
    packet(184, &words)
}

pub fn message(packets: &[Vec<u8>]) -> Vec<u8> {
    let mut message = (packets.len() as u16).to_be_bytes().to_vec();
    for packet in packets {
        message.extend((packet.len() as u16).to_be_bytes());
        message.extend(packet);
    }
    message
}
