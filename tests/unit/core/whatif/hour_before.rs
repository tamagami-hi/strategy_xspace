use super::*;
use crate::whatif::later::tests::week;
use crate::whatif::spot::Minutes;

fn judged() -> Judged {
    let held = &week().0.held;
    let day = held.market.days().into_iter().next_back().unwrap();
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

#[test]
fn an_hour_is_held_against_what_the_option_prices_expect_of_it_by_the_clock() {
    let mut day = judged();
    let start = day.hours.open + 2 * AN_HOUR;
    let from = start - AN_HOUR;
    let closes: Vec<(u64, f64)> = day
        .minutes
        .within(day.hours.open, day.hours.close)
        .collect();
    let stands = day.minutes.at(start).unwrap();
    let height = day.cut(start).unwrap().height;
    let usual = height * day.clock().between(from, start).sqrt();
    let mut with = |times: f64, minutes: usize| {
        let step = times * usual / (minutes as f64).sqrt();
        let held = closes.iter().filter_map(|(second, close)| {
            let ago = (start.checked_sub(*second)? / 60) as usize;
            let moved = if ago.is_multiple_of(2) { 0.0 } else { step };
            let close = if ago > 60 {
                *close
            } else {
                stands * moved.exp()
            };
            (ago <= minutes || ago > 60).then_some((*second, close))
        });
        day.minutes = Minutes::of_closes(held);
        HourBefore::of(&day, start)
    };
    for (times, found) in [
        (0.74, HourBefore::Calm),
        (0.76, HourBefore::Usual),
        (1.24, HourBefore::Usual),
        (1.26, HourBefore::Lively),
    ] {
        assert_eq!(with(times, 60), Some(found), "{times}");
    }
    assert_eq!(with(1.0, 50), Some(HourBefore::Usual), "50 moves of 60");
    assert_eq!(with(1.0, 49), None, "a longer gap says nothing");
}

#[test]
fn the_first_hour_of_a_day_has_none_before_it_and_what_comes_later_changes_nothing() {
    let mut day = judged();
    let open = day.hours.open;
    assert_eq!(HourBefore::of(&day, open + AN_HOUR - 60), None);
    let start = open + AN_HOUR + 1_800;
    let found = HourBefore::of(&day, start);
    assert!(found.is_some());
    let until = day.minutes.within(open - 1, start).collect::<Vec<_>>();
    day.minutes = Minutes::of_closes(until);
    assert_eq!(HourBefore::of(&day, start), found);
}
