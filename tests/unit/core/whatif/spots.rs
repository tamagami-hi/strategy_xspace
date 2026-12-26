use super::*;
use crate::tables::RiskFreeRateRow;
use crate::whatif::past_day::NightKind;
use crate::whatif::spot::tests::sessions;
use time::macros::date;

const NO_RATES: [RiskFreeRateRow; 0] = [];
const MONDAY: Date = date!(2021 - 01 - 04);
const TUESDAY: Date = date!(2021 - 01 - 05);

fn minutes_of(date: Date, held: impl Iterator<Item = u64>) -> Minutes {
    let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
    let price = |minute: u64| 14_000.0 + minute as f64;
    Minutes::made(
        [(hours.open, 14_000.0)],
        held.map(|minute| (hours.open + 60 * minute, price(minute))),
    )
}

fn spot(date: Date, minutes: u64) -> Spot {
    Spot {
        index: Index::Nifty,
        minutes: Ok(minutes_of(date, 1..=minutes)),
        vix: Some(14.0),
        files: Files::new(),
        missed: Missed::new(),
    }
}

fn past(
    date: Date,
    spot: &Spot,
    evening: Option<(Date, Option<&Spot>)>,
) -> Result<PastDay, String> {
    let sessions = sessions();
    let tables = Tables {
        sessions: &sessions,
        rates: &NO_RATES,
        holidays: &[],
        admin_sha256: "",
    };
    spot.past_day(date, evening, tables)
}

#[test]
fn an_evening_session_of_an_hour_teaches_the_clock_nothing() {
    let evening = spot(MONDAY, 375);
    let evening = Some((MONDAY, Some(&evening)));
    assert!(past(TUESDAY, &spot(TUESDAY, 375), evening).is_ok());
    let short = past(TUESDAY, &spot(TUESDAY, 60), evening);
    assert_eq!(short.unwrap_err(), "short_session");
    let august = date!(2026 - 08 - 04);
    let day = past(august, &spot(august, 375), evening).unwrap();
    assert!(day.auction.unwrap() > 0.0);
}

#[test]
fn a_day_on_which_the_index_was_halted_teaches_the_clock_nothing() {
    let (before, day) = (date!(2020 - 03 - 12), date!(2020 - 03 - 13));
    let evening = spot(before, 375);
    let moving = spot(day, 375);
    let closes = moving.minutes.as_ref().unwrap().within(0, u64::MAX);
    let halted = closes.enumerate().map(|(at, (second, price))| {
        let stands = (5..50).contains(&at);
        (second, if stands { 13_000.0 } else { price })
    });
    let halted = Spot {
        minutes: Ok(Minutes::of_closes(halted)),
        ..spot(day, 0)
    };
    let past = |spot: &Spot| past(day, spot, Some((before, Some(&evening))));
    assert!(past(&moving).is_ok());
    assert_eq!(past(&halted).unwrap_err(), "index_stood_still");
}

#[test]
fn a_day_whose_evening_is_not_held_or_not_read_teaches_the_clock_nothing_and_says_which() {
    let day = spot(TUESDAY, 375);
    let gone = past(TUESDAY, &day, None);
    assert_eq!(gone.unwrap_err(), "evening_not_held");
    let locked = past(TUESDAY, &day, Some((MONDAY, None)));
    assert_eq!(locked.unwrap_err(), "no_vix");
}

#[test]
fn the_night_begins_at_the_index_s_last_five_minutes_or_is_not_held() {
    let night = |date: Date, next: Date, minutes| {
        let evening = spot(date, minutes);
        let day = past(next, &spot(next, 375), Some((date, Some(&evening))));
        day.unwrap().night
    };
    let from = |close: f64| Some((NightKind::Ordinary, (14_000.0 / close).ln()));
    assert_eq!(night(MONDAY, TUESDAY, 375), from(14_375.0));
    assert_eq!(night(MONDAY, TUESDAY, 371), from(14_371.0));
    assert_eq!(night(MONDAY, TUESDAY, 370), None);
    let (august, next) = (date!(2026 - 08 - 04), date!(2026 - 08 - 05));
    assert_eq!(night(august, next, 375), from(14_375.0));
    assert_eq!(night(august, next, 374), None, "before the auction ends");
}

#[test]
fn a_last_minute_near_the_close_is_the_evening_s_only_on_a_day_mostly_held() {
    let hours = Hours::of(&sessions(), Index::Nifty, MONDAY).unwrap();
    let last = |held: std::ops::RangeInclusive<u64>| {
        let last = hours.last_word(&minutes_of(MONDAY, held));
        last.map(|(_, price)| price)
    };
    assert_eq!(last(1..=375), Some(14_375.0));
    assert_eq!(last(1..=371), Some(14_371.0));
    assert_eq!(last(1..=370), None);
    assert_eq!(last(188..=376), Some(14_376.0));
    assert_eq!(last(189..=376), None, "a session of three hours");
}
