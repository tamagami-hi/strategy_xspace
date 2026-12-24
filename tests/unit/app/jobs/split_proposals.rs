use super::*;
use ssp_core::tables::DayKind;
use time::macros::date;

#[test]
fn a_ratio_no_split_or_bonus_gives_is_a_lot_revision() {
    let given = [(2, 1), (20, 1), (3, 2), (5, 4), (5, 2)];
    assert!(
        given
            .iter()
            .all(|(new, old)| is_given_by_a_split(*new, *old))
    );
    let revised = [(1, 2), (1, 10), (19, 28), (4, 5), (13, 10), (7, 6), (11, 4)];
    assert!(
        !revised
            .iter()
            .any(|(new, old)| is_given_by_a_split(*new, *old))
    );
}

#[test]
fn the_first_day_is_the_session_after_the_file_s_day() {
    let christmas = HolidayRow {
        date: date!(2026 - 12 - 25),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    let next = |day| next_session(std::slice::from_ref(&christmas), day);
    assert_eq!(next(date!(2026 - 11 - 27)), Some(date!(2026 - 11 - 30)));
    assert_eq!(next(date!(2026 - 12 - 22)), Some(date!(2026 - 12 - 23)));
    assert_eq!(next(date!(2026 - 12 - 24)), Some(date!(2026 - 12 - 28)));
}
