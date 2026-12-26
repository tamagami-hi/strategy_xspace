use super::*;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::judging::tests::asked;
use crate::whatif::price::tests::play;

#[test]
fn a_day_without_small_moves_has_none_and_the_ends_are_those_of_the_day() {
    let play = play(1);
    let found = asked((&play, &play.today), REMEMBERS, &[30, 280], |start| {
        small_seen(start, &start.read.smiles()).unwrap()
    });
    let found: Vec<SmallSeen> = found.into_iter().map(|day| day.found.unwrap()).collect();
    for squares in found[0].squares {
        let [gap, tilt, bend] = squares.map(Option::unwrap);
        assert!(
            gap[0] < 1e-9 && tilt[0] < 1e-4 && bend[0] < 1e-2,
            "{gap:?} {tilt:?} {bend:?}"
        );
        assert!(gap[1] < 1e-9 && tilt[1] < 1e-4);
    }
    let asked = found[1].squares.map(|squares| squares[1].is_some());
    assert_eq!(asked, [true, true, false, true]);
}

#[test]
fn a_spread_within_fifteen_in_a_hundred_passes_and_each_group_by_itself() {
    let day = |days_left: usize, by: f64| SmallSeen {
        date: Date::MIN,
        days_left,
        squares: [[Some([4.0, 4.0 * by * by]); SMALL]; AFTER.len()],
    };
    let of = |by: f64| small_marks(&[day(0, 1.0), day(0, 1.0), day(3, by), day(4, by)]);
    let marks = of(1.14);
    assert_eq!(marks.len(), 2 * AFTER.len() * SMALL);
    assert!(marks.iter().all(|mark| mark.passes && mark.days == 2));
    assert_eq!(marks[0].what, "gap after 15_minutes");
    for by in [1.16, 0.84] {
        for mark in of(by) {
            assert_eq!(mark.passes, mark.group == LEFT[0], "{by}");
        }
    }
}
