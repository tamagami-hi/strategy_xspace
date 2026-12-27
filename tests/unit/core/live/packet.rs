use super::*;
use crate::live::ticks::{index, leg, message};

#[test]
fn a_message_gives_each_of_its_packets_in_paise() {
    let bytes = message(&[
        index(256_265, 2_455_005, 2_450_000),
        leg(12_345_602, 10_015, 1_875),
    ]);
    let heard = vec![
        Heard::Index {
            token: 256_265,
            last: 2_455_005,
            close: 2_450_000,
        },
        Heard::Leg {
            token: 12_345_602,
            last: 10_015,
            volume: 1_875,
        },
    ];
    assert_eq!(read_message(&bytes), Ok(Message { heard, unread: 0 }));
}

#[test]
fn the_shorter_packets_of_each_kind_are_read_alike() {
    let shorter = |packet: Vec<u8>, length| packet[..length].to_vec();
    let bytes = message(&[shorter(index(9, 100, 90), 28), shorter(leg(2, 50, 7), 44)]);
    let read = read_message(&bytes).unwrap();
    assert_eq!(read.heard.len(), 2);
    assert_eq!(read.unread, 0);
}

#[test]
fn a_heartbeat_says_nothing_and_is_no_fault() {
    for beat in [&[][..], &[0][..]] {
        assert_eq!(read_message(beat), Ok(Message::default()));
    }
}

#[test]
fn a_packet_of_an_unknown_length_is_counted_and_the_next_one_read() {
    let bytes = message(&[vec![0; 8], leg(2, 50, 7)]);
    let read = read_message(&bytes).unwrap();
    assert_eq!((read.heard.len(), read.unread), (1, 1));
}

#[test]
fn a_message_cut_short_is_refused_at_its_packet() {
    let whole = message(&[index(9, 1_000, 90), leg(2, 50, 7)]);
    assert_eq!(read_message(&whole[..whole.len() - 1]), Err(CutShort(2)));
    assert_eq!(read_message(&whole[..20]), Err(CutShort(1)));
    assert_eq!(read_message(&whole[..3]), Err(CutShort(1)));
}
