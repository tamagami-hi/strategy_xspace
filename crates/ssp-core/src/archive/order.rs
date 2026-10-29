#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRef {
    pub segment: usize,
    pub entry: usize,
    pub timestamp_ms: u64,
    pub sequence: u64,
}

impl FrameRef {
    pub fn second(&self) -> u64 {
        self.timestamp_ms / 1000
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Merged {
    pub kept: Vec<FrameRef>,
    pub duplicates: u64,
}

pub fn merge(mut frames: Vec<FrameRef>) -> Merged {
    let total = frames.len();
    frames.sort_by_key(|frame| frame.timestamp_ms);
    let mut kept: Vec<FrameRef> = Vec::with_capacity(total);
    for frame in frames {
        match kept.last_mut() {
            Some(last) if last.second() == frame.second() => *last = frame,
            _ => kept.push(frame),
        }
    }
    Merged {
        duplicates: (total - kept.len()) as u64,
        kept,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/order.rs"]
mod tests;
