use super::*;
use time::macros::date;

fn rise(day: Date, is_split_or_bonus: bool) -> LotRise {
    LotRise {
        symbol: "TECHM".to_string(),
        day,
        first_day: None,
        earliest: None,
        was: 600,
        lot: 640,
        is_split_or_bonus,
    }
}

fn row(first_day: Date, lots_day: Option<Date>) -> EnteredSplit {
    EnteredSplit {
        id: 1,
        symbol: "TECHM".to_string(),
        first_day,
        lots_day,
        new_shares: 16,
        old_shares: 15,
        kind: None,
        event: None,
        is_confirmed: false,
        is_removed: false,
    }
}

const TUESDAY: Date = date!(2026 - 12 - 15);
const THURSDAY: Date = date!(2026 - 12 - 17);
const MONDAY: Date = date!(2026 - 12 - 21);

fn days_left(rises: &[LotRise], rows: &[EnteredSplit]) -> Vec<Date> {
    let left = unexplained(rises, rows, &[]);
    left.into_iter().map(|rise| rise.day).collect()
}

#[test]
fn a_row_explains_one_rise_the_nearest() {
    let rises = [rise(TUESDAY, false), rise(MONDAY, false)];
    let after = |day: Date| day.next_day().unwrap();
    assert_eq!(days_left(&rises, &[row(after(TUESDAY), None)]), [MONDAY]);
    assert_eq!(days_left(&rises, &[row(after(MONDAY), None)]), [TUESDAY]);
    let both = [row(after(TUESDAY), None), row(after(MONDAY), None)];
    assert_eq!(days_left(&rises, &both), [Date::MIN; 0]);
}

#[test]
fn a_split_s_own_row_leaves_the_rise_of_the_week_after() {
    let rises = [rise(TUESDAY, true), rise(MONDAY, false)];
    let split = row(date!(2026 - 12 - 16), None);
    assert_eq!(days_left(&rises, &[split]), [MONDAY]);
    let moved = row(date!(2026 - 12 - 22), Some(TUESDAY));
    assert_eq!(
        days_left(&rises, &[moved]),
        [MONDAY],
        "proposed from Tuesday's file"
    );
}

#[test]
fn a_split_beside_another_event_s_row_is_left_to_be_told() {
    let rights = |first_day| EnteredSplit {
        event: Some("rights".to_string()),
        ..row(first_day, None)
    };
    let own_rise = [rise(TUESDAY, false), rise(MONDAY, true)];
    let first = rights(date!(2026 - 12 - 16));
    assert_eq!(days_left(&own_rise, std::slice::from_ref(&first)), [MONDAY]);
    let alone = [rise(MONDAY, true)];
    assert_eq!(
        days_left(&alone, &[first]),
        [MONDAY],
        "its own lot did not rise"
    );
    let edited = EnteredSplit {
        lots_day: Some(MONDAY),
        ..rights(date!(2026 - 12 - 22))
    };
    assert_eq!(days_left(&alone, &[edited]), [Date::MIN; 0]);
}

#[test]
fn a_proposal_removed_puts_its_split_away_and_no_other_rise() {
    let removed = |lots_day| EnteredSplit {
        is_removed: true,
        ..row(date!(2026 - 12 - 22), lots_day)
    };
    let split = [rise(MONDAY, true)];
    assert_eq!(days_left(&split, &[removed(Some(MONDAY))]), [Date::MIN; 0]);
    assert_eq!(
        days_left(&split, &[removed(None)]),
        [MONDAY],
        "entered by hand"
    );
    let rights = [rise(MONDAY, false)];
    assert_eq!(days_left(&rights, &[removed(Some(MONDAY))]), [MONDAY]);
}

#[test]
fn between_two_as_near_the_row_explains_the_earlier() {
    let rises = [rise(TUESDAY, false), rise(THURSDAY, false)];
    let between = row(date!(2026 - 12 - 16), None);
    assert_eq!(days_left(&rises, &[between]), [THURSDAY]);
}

#[test]
fn a_row_of_another_stock_or_more_than_ten_days_away_explains_nothing() {
    let rises = [rise(TUESDAY, false)];
    let another = EnteredSplit {
        symbol: "INFY".to_string(),
        ..row(date!(2026 - 12 - 16), None)
    };
    let far = row(date!(2026 - 12 - 26), None);
    assert_eq!(days_left(&rises, &[another, far]), [TUESDAY]);
    assert_eq!(
        days_left(&rises, &[row(date!(2026 - 12 - 25), None)]),
        [Date::MIN; 0]
    );
}

#[test]
fn a_rise_put_away_is_left_out_on_its_own_day_alone() {
    let rises = [rise(TUESDAY, false), rise(MONDAY, false)];
    let left = unexplained(&rises, &[], &[("TECHM".to_string(), MONDAY)]);
    assert_eq!(left, rises[..1]);
}
