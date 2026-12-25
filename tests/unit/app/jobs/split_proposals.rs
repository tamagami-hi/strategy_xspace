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

fn told(changed: &[Changed]) -> Vec<String> {
    let rises = unexplained_rises(changed);
    rises.into_iter().map(|rise| rise.symbol).collect()
}

#[test]
fn a_rise_no_split_gives_is_told_and_a_fall_or_a_split_is_not() {
    let day = date!(2026 - 11 - 27);
    let bonus = Changed {
        new_shares: 2,
        old_shares: 1,
        ..changed("TECHM", day, (600, 1_200))
    };
    let two_ratios = Changed {
        is_one_ratio: false,
        ..changed("GMRAIRPORT", day, (500, 1_000))
    };
    let fall = changed("ITC", day, (3_100, 2_900));
    assert_eq!(told(&[bonus, two_ratios, fall]), ["GMRAIRPORT"]);
}

#[test]
fn a_day_on_which_more_than_three_stocks_change_is_a_revision_and_tells_nothing() {
    let (busy, quiet) = (date!(2026 - 10 - 27), date!(2026 - 10 - 28));
    let named = ["DLF", "LT", "ITC", "CIPLA"];
    let four = named.map(|name| changed(name, busy, (100, 130)));
    assert_eq!(told(&four), Vec::<String>::new());
    assert_eq!(told(&four[1..]), ["LT", "ITC", "CIPLA"]);
    let apart = [&four[1..], &[changed("DLF", quiet, (100, 130))]].concat();
    assert_eq!(told(&apart).len(), 4);
}
