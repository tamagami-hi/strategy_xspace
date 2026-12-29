use super::Paths;
use crate::whatif::fades::Small;
use std::ops::Range;

impl Paths {
    pub fn small(&self, path: usize, minute: usize) -> Small {
        self.fades.at(path, minute)
    }

    pub(in crate::whatif) fn small_of(
        &self,
        paths: Range<usize>,
        minutes: usize,
        found: &mut Vec<Small>,
    ) {
        let wide = paths.len();
        found.resize(wide * minutes, Small::default());
        for (lane, path) in paths.enumerate() {
            for (minute, small) in found[lane..].iter_mut().step_by(wide).enumerate() {
                *small = self.fades.at(path, minute);
            }
        }
    }

    pub fn halve_after(&self) -> Small {
        self.fades.halves
    }
}
