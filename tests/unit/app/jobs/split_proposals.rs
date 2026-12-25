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

fn changed(underlying: &str, day: Date, (was, lot): (i32, i32)) -> Changed {
    Changed {
        underlying: underlying.to_string(),
        day,
        was_day: day - Duration::days(1),
        file_name: "f".to_string(),
        new_shares: lot,
        old_shares: was,
        expiry: date!(2026 - 12 - 29),
        lot,
        was,
        is_rise: lot > was,
        is_one_ratio: true,
    }
}

#[test]
fn every_rise_is_kept_with_its_first_day_and_whether_a_split_gives_it_and_no_fall_is() {
    let friday = date!(2026 - 11 - 27);
    let bonus = Changed {
        new_shares: 2,
        old_shares: 1,
        ..changed("TECHM", friday, (600, 1_200))
    };
    let two_ratios = Changed {
        is_one_ratio: false,
        ..changed("GMRAIRPORT", friday, (500, 1_000))
    };
    let fall = changed("ITC", friday, (3_100, 2_900));
    let kept = rises_of(&[bonus, fall, two_ratios], &[]);
    let rise = |symbol: &str, was, lot, is_split_or_bonus| LotRise {
        symbol: symbol.to_string(),
        day: friday,
        first_day: Some(date!(2026 - 11 - 30)),
        earliest: None,
        was,
        lot,
        is_split_or_bonus,
    };
    let expected = [
        rise("TECHM", 600, 1_200, true),
        rise("GMRAIRPORT", 500, 1_000, false),
    ];
    assert_eq!(kept, expected);
}

#[test]
fn a_rise_after_a_file_not_read_keeps_the_earliest_day_it_can_be_from() {
    let wednesday = date!(2026 - 12 - 23);
    let after = |was_day| Changed {
        was_day,
        ..changed("LT", wednesday, (100, 130))
    };
    let earliest = |was_day| rises_of(&[after(was_day)], &[])[0].earliest;
    assert_eq!(earliest(date!(2026 - 12 - 22)), None);
    let friday = date!(2026 - 12 - 18);
    assert_eq!(earliest(friday), Some(date!(2026 - 12 - 22)));
}
