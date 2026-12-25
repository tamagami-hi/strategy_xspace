use super::*;
use crate::candles::calendar::CandleDate;
use crate::tables::DayKind;
use time::macros::date;

pub(crate) fn calendar(dates: &[Date]) -> Calendar {
    let held = |date: &Date| CandleDate {
        date: *date,
        spot: true,
        chain: true,
        vix: true,
        futures: false,
    };
    Calendar {
        days: dates.iter().map(held).collect(),
        ..Calendar::default()
    }
}

fn trading(calendar: &Calendar) -> TradingDays {
    TradingDays::held(calendar, Exchange::Nse, &[])
}

fn one_expiry(expiry: Date) -> impl FnOnce(&[Date]) -> BTreeMap<Date, Date> {
    move |dates| dates.iter().map(|date| (*date, expiry)).collect()
}

#[test]
fn a_locked_day_is_absent_from_the_free_days_and_its_header_is_never_asked_for() {
    let held = calendar(&[
        date!(2023 - 12 - 29),
        date!(2024 - 01 - 01),
        date!(2024 - 06 - 04),
        date!(2024 - 12 - 31),
        date!(2025 - 01 - 01),
        date!(2026 - 08 - 31),
        date!(2026 - 09 - 01),
    ]);
    let free = [
        date!(2023 - 12 - 29),
        date!(2025 - 01 - 01),
        date!(2026 - 08 - 31),
    ];
    let listed = free_days(Index::Nifty, &held, &trading(&held), |dates| {
        assert_eq!(dates, free);
        dates.iter().map(|date| (*date, *date)).collect()
    });
    let dates: Vec<Date> = listed.days.iter().map(|day| day.day().date).collect();
    assert_eq!(dates, free);
    let spots: Vec<Date> = free_spots(Index::Nifty, &held, &trading(&held))
        .iter()
        .map(|spot| spot.date())
        .collect();
    assert_eq!(spots, free);
}

#[test]
fn no_day_of_sensex_is_free() {
    let held = calendar(&[date!(2023 - 08 - 07), date!(2025 - 01 - 01)]);
    let listed = free_days(Index::Sensex, &held, &trading(&held), |dates| {
        assert!(dates.is_empty());
        BTreeMap::new()
    });
    assert!(listed.days.is_empty());
    assert!(free_spots(Index::Sensex, &held, &trading(&held)).is_empty());
    assert_eq!(
        Lock::on(Index::Sensex, date!(2023 - 08 - 07)),
        Some(Lock::Sensex)
    );
    assert_eq!(Lock::on(Index::Nifty, date!(2023 - 08 - 07)), None);
}

#[test]
fn the_trading_days_left_are_the_held_days_after_it_up_to_its_expiry() {
    let held = calendar(&[
        date!(2023 - 03 - 02),
        date!(2023 - 03 - 03),
        date!(2023 - 03 - 06),
        date!(2023 - 03 - 08),
        date!(2023 - 03 - 09),
    ]);
    let listed = free_days(
        Index::Nifty,
        &held,
        &trading(&held),
        one_expiry(date!(2023 - 03 - 09)),
    );
    let left: Vec<usize> = listed.days.iter().map(|day| day.day().days_left).collect();
    assert_eq!(left, [4, 3, 2, 1, 0]);
    assert_eq!(listed.days[0].day().expiry, date!(2023 - 03 - 09));
}

#[test]
fn a_day_without_an_expiry_or_whose_expiry_is_not_held_is_left_out_by_name() {
    let held = calendar(&[
        date!(2023 - 03 - 06),
        date!(2023 - 03 - 07),
        date!(2023 - 03 - 09),
    ]);
    let listed = free_days(Index::Nifty, &held, &trading(&held), |_| {
        BTreeMap::from([
            (date!(2023 - 03 - 06), date!(2023 - 03 - 08)),
            (date!(2023 - 03 - 09), date!(2023 - 03 - 09)),
        ])
    });
    assert_eq!(
        listed.left_out,
        [
            (date!(2023 - 03 - 06), LeftOut::ExpiryNotHeld),
            (date!(2023 - 03 - 07), LeftOut::NoExpiry),
        ]
    );
    assert_eq!(listed.days.len(), 1);
}

#[test]
fn an_evening_session_on_a_holiday_is_no_trading_day_and_a_full_saturday_is_one() {
    let held = calendar(&[
        date!(2020 - 01 - 31),
        date!(2020 - 02 - 01),
        date!(2020 - 11 - 14),
        date!(2021 - 11 - 04),
    ]);
    let row = |date, kind| HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind,
    };
    let holidays = [
        row(date!(2020 - 02 - 01), DayKind::FullSession),
        row(date!(2021 - 11 - 04), DayKind::Holiday),
    ];
    let trading = TradingDays::held(&held, Exchange::Nse, &holidays);
    assert_eq!(
        trading.dates(),
        [date!(2020 - 01 - 31), date!(2020 - 02 - 01)]
    );
    let listed = free_days(Index::Nifty, &held, &trading, |dates| {
        dates.iter().map(|date| (*date, *date)).collect()
    });
    assert_eq!(listed.days.len(), 2);
    assert_eq!(
        listed.left_out,
        [
            (date!(2020 - 11 - 14), LeftOut::NoTradingDay),
            (date!(2021 - 11 - 04), LeftOut::NoTradingDay),
        ]
    );
}

#[test]
fn the_days_before_and_after_a_date_are_the_nearest_held_ones() {
    let held = trading(&calendar(&[
        date!(2023 - 03 - 03),
        date!(2023 - 03 - 06),
        date!(2023 - 03 - 08),
    ]));
    assert_eq!(
        held.before(date!(2023 - 03 - 06)),
        Some(date!(2023 - 03 - 03))
    );
    assert_eq!(held.before(date!(2023 - 03 - 03)), None);
    assert_eq!(
        held.after(date!(2023 - 03 - 06)),
        Some(date!(2023 - 03 - 08))
    );
    assert_eq!(held.after(date!(2023 - 03 - 08)), None);
    assert_eq!(
        held.through(date!(2023 - 03 - 03), date!(2023 - 03 - 07)),
        None
    );
    assert!(held.holds(date!(2023 - 03 - 08)));
}
