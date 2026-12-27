use crate::archive::wire::array;

const LONGEST_HEARTBEAT: usize = 1;
const INDEX_LENGTHS: [usize; 2] = [28, 32];
const LEG_LENGTHS: [usize; 2] = [44, 184];
const LAST_AT: usize = 4;
const VOLUME_AT: usize = 16;
const CLOSE_AT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Index { token: u32, last: i64, close: i64 },
    Leg { token: u32, last: i64, volume: u64 },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub heard: Vec<Heard>,
    pub unread: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a message ends before its packet {0}")]
pub struct CutShort(pub usize);

fn word(packet: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(array(&packet[at..at + 4]))
}

fn read_packet(packet: &[u8]) -> Option<Heard> {
    let paise = |at| i64::from(word(packet, at));
    match packet.len() {
        length if INDEX_LENGTHS.contains(&length) => Some(Heard::Index {
            token: word(packet, 0),
            last: paise(LAST_AT),
            close: paise(CLOSE_AT),
        }),
        length if LEG_LENGTHS.contains(&length) => Some(Heard::Leg {
            token: word(packet, 0),
            last: paise(LAST_AT),
            volume: u64::from(word(packet, VOLUME_AT)),
        }),
        _ => None,
    }
}

pub fn read_message(bytes: &[u8]) -> Result<Message, CutShort> {
    let mut message = Message::default();
    if bytes.len() <= LONGEST_HEARTBEAT {
        return Ok(message);
    }
    let (packets, mut rest) = bytes.split_first_chunk::<2>().ok_or(CutShort(0))?;
    for at in 1..=usize::from(u16::from_be_bytes(*packets)) {
        let (length, after) = rest.split_first_chunk::<2>().ok_or(CutShort(at))?;
        let length = usize::from(u16::from_be_bytes(*length));
        let (packet, after) = after.split_at_checked(length).ok_or(CutShort(at))?;
        rest = after;
        match read_packet(packet) {
            Some(heard) => message.heard.push(heard),
            None => message.unread += 1,
        }
    }
    Ok(message)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/packet.rs"]
mod tests;
