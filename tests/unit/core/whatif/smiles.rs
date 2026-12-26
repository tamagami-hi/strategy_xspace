use super::*;
use crate::whatif::behind::tests::{Played, TILT};
use crate::whatif::price::tests::{Play, play};

#[test]
fn a_day_s_smile_is_read_at_every_minute_as_it_stood_then() {
    let Play { world, mut today } = play(1);
    for (at, height) in today.heights.iter_mut().enumerate() {
        *height = 0.0085 * (1.0 + at as f64 / 1_000.0);
    }
    let timed = world.timed(today.day);
    let played = Played {
        made: &today,
        timed: &timed,
    };
    let smiles = Smiles::of(&played, &timed);
    assert_eq!((smiles.minutes.len(), smiles.small.marks.len()), (376, 76));
    assert_eq!(smiles.minutes[0], None);
    for at in [1, 90, 300, 375] {
        let read = smiles.minutes[at].unwrap();
        assert!((read.height / today.heights[at] - 1.0).abs() < 0.01, "{at}");
        assert!((read.tilt - TILT).abs() < 0.01, "{}", read.tilt);
    }
    let known = world.known(&today, 200);
    assert_eq!(smiles.small.marks[..=40], known.small().marks[..]);
}
