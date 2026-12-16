use super::grid::{Axis, SourceGrid};
use aws_lc_rs::digest::{Context, SHA256};

struct Fingerprint(Context);
impl Fingerprint {
    fn number(&mut self, value: u64) {
        self.0.update(&value.to_le_bytes());
    }
    fn string(&mut self, value: &str) {
        self.number(value.len() as u64);
        self.0.update(value.as_bytes());
    }
    fn slots(&mut self, slots: &[u32]) {
        self.number(slots.len() as u64);
        for slot in slots {
            self.0.update(&slot.to_le_bytes());
        }
    }
}

pub(crate) fn grid_digest(grid: &SourceGrid) -> [u8; 32] {
    let mut hash = Fingerprint(Context::new(&SHA256));
    hash.0.update(b"SSPGRIDMETA2");
    hash.string(grid.source());
    hash.string(&grid.date().to_string());
    hash.number(grid.len() as u64);
    hash.number(grid.duplicates());
    hash.number(grid.refused_frames());
    hash.0.update(&[u8::from(grid.axis_untrusted())]);
    for capture in &grid.captures {
        hash.0.update(&capture.second.to_le_bytes());
        hash.number(capture.timestamp_ms);
        hash.0.update(&capture.axis.to_le_bytes());
    }
    hash.number(grid.axes.len() as u64);
    for axis in &grid.axes {
        match axis {
            Axis::Chain {
                expiry,
                strikes,
                slots,
            } => {
                hash.0.update(&[1]);
                hash.string(&expiry.to_string());
                hash.number(strikes.len() as u64);
                for strike in strikes {
                    hash.0.update(&strike.to_le_bytes());
                }
                hash.slots(slots);
            }
            Axis::Matrix(rows) => {
                hash.0.update(&[2]);
                hash.number(rows.len() as u64);
                for row in rows {
                    hash.string(&row.symbol);
                    hash.0.update(&row.spot.to_le_bytes());
                    hash.number(row.futures.len() as u64);
                    for (expiry, slot) in &row.futures {
                        hash.string(&expiry.to_string());
                        hash.0.update(&slot.to_le_bytes());
                    }
                }
            }
        }
    }
    hash.number(grid.keys().len() as u64);
    for key in grid.keys().keys() {
        hash.string(&key.to_string());
    }
    hash.number(grid.presence.len() as u64);
    hash.0.update(&grid.presence);
    let digest = hash.0.finish();
    let mut bytes = [0; 32];
    bytes.copy_from_slice(digest.as_ref());
    bytes
}
