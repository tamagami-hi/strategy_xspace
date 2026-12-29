use super::Pricer;
use crate::greeks::lanes::WIDE;
use crate::whatif::fades::{GAP, Small};
use std::ops::Range;

const A_BLOCK: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathAt {
    pub spot: f64,
    pub height: f64,
    pub grown: f64,
    pub times: f64,
    pub mean: f64,
    pub small: Small,
}

impl PathAt {
    pub(super) fn widened(&self) -> f64 {
        let gap = self.small[GAP];
        1.0 + gap * (1.0 + gap / 2.0)
    }
}

impl Pricer<'_> {
    pub(super) fn each_eight(&self, mut each: impl FnMut((usize, Range<usize>), &[PathAt; WIDE])) {
        let (count, minutes) = (self.paths.count, self.minutes.len());
        let mut small = Vec::new();
        for from in (0..count).step_by(A_BLOCK) {
            let block = from..count.min(from + A_BLOCK);
            self.paths.small_of(block.clone(), minutes, &mut small);
            for (at, small) in small.chunks(block.len()).enumerate() {
                for from in block.clone().step_by(WIDE) {
                    let some = from..block.end.min(from + WIDE);
                    let stands = std::array::from_fn(|lane| {
                        let path = (from + lane).min(some.end - 1);
                        self.stand((path, at), small[path - block.start])
                    });
                    each((at, some), &stands);
                }
            }
        }
    }

    pub fn path_at(&self, path: usize, minute: usize) -> PathAt {
        self.stand((path, minute), self.paths.small(path, minute))
    }

    fn stand(&self, (path, minute): (usize, usize), small: Small) -> PathAt {
        let read = |of: &[f32]| f64::from(of[path]);
        PathAt {
            spot: read(self.paths.spot(minute)),
            height: read(self.paths.height(minute)),
            grown: read(self.paths.grown(minute)),
            times: 1.0,
            mean: read(&self.means[minute * self.paths.count..]),
            small,
        }
    }
}
