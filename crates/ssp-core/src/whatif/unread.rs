use crate::whatif::clock::averaged_window;
use crate::whatif::fades::Read;
use crate::whatif::growth::{Growth, gone};
use crate::whatif::past::MARK_EVERY;
use crate::whatif::spot::MINUTE;
use time::Date;

const EVERY: usize = MARK_EVERY as usize;

pub fn unread_from(expiry: Date, days_left: usize, open: u64) -> usize {
    let window = averaged_window(expiry).filter(|_| days_left == 0);
    window.map_or(usize::MAX, |(opens, _)| ((opens - open) / MINUTE) as usize)
}

pub fn less_usual(
    marks: &[Read],
    (left, unread_from): (&[f64], usize),
    growth: Option<&Growth>,
) -> Vec<Read> {
    let marks = marks.iter().zip(left.iter().step_by(EVERY)).enumerate();
    let marks = marks.map(|(mark, ([gap, tilt, bend], left))| {
        let usual = growth.map_or(0.0, |growth| growth.one_move_away(gone(*left)) - 1.0);
        match mark * EVERY <= unread_from {
            true => [*gap, *tilt, bend.map(|bend| bend - usual)],
            false => [*gap, None, None],
        }
    });
    marks.collect()
}
