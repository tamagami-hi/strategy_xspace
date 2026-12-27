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

pub(crate) fn closed(held: &[Date]) -> Vec<HolidayRow> {
    let first = held.first().copied();
    let every = std::iter::successors(first, |date| date.next_day());
    every
        .take_while(|date| held.last().is_some_and(|last| date < last))
        .filter(|date| !held.contains(date))
        .map(|date| holiday(date, DayKind::Holiday))
        .collect()
}

fn holiday(date: Date, kind: DayKind) -> HolidayRow {
    HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind,
    }
}

fn trading(calendar: &Calendar) -> TradingDays {
    let held: Vec<Date> = calendar.days.iter().map(|day| day.date).collect();
    TradingDays::held(calendar, Exchange::Nse, &closed(&held))
}

fn left_out(listing: &Listing<FreeDay>) -> Vec<(Date, &'static str)> {
    let named = listing.left_out.iter();
    named.map(|(date, reason)| (*date, reason.name())).collect()
}

fn one_expiry(expiry: Date) -> impl FnOnce(&[Date]) -> BTreeMap<Date, Date> {
    move |dates| dates.iter().map(|date| (*date, expiry)).collect()
}

#[test]
fn banknifty_and_finnifty_are_locked_on_the_days_nifty_is_and_tick_by_their_own_minutes() {
    for (date, lock) in [
        (date!(2023 - 12 - 29), None),
        (date!(2024 - 01 - 01), Some(Lock::Year2024)),
        (date!(2024 - 12 - 31), Some(Lock::Year2024)),
        (date!(2025 - 01 - 01), None),
        (date!(2026 - 08 - 31), None),
        (date!(2026 - 09 - 01), Some(Lock::SinceSeptember2026)),
        (date!(2026 - 12 - 24), Some(Lock::SinceSeptember2026)),
        (date!(2026 - 12 - 28), None),
        (date!(2027 - 03 - 01), None),
    ] {
        for index in [Index::Nifty, Index::Banknifty, Index::Finnifty] {
            assert_eq!(Lock::on(index, date), lock, "{index:?} {date}");
        }
        assert_eq!(Lock::on(Index::Sensex, date), Some(Lock::Sensex));
    }
    let clocks = Index::ALL.map(|index| (index.name(), index.clock_index().name()));
    let expected = [
        ("NIFTY", "NIFTY"),
        ("BANKNIFTY", "BANKNIFTY"),
        ("FINNIFTY", "FINNIFTY"),
        ("SENSEX", "NIFTY"),
    ];
    assert_eq!(clocks, expected);
    for index in Index::ALL {
        assert_eq!(Index::from_name(index.name()), Some(index));
    }
    for index in [Index::Banknifty, Index::Finnifty] {
        assert_eq!(index.exchange(), Exchange::Nse);
    }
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
    let bank = free_days(Index::Banknifty, &held, &trading(&held), |dates| {
        dates.iter().map(|date| (*date, *date)).collect()
    });
    let of_bank = bank.days.iter();
    assert!(of_bank.clone().all(|day| day.index() == Index::Banknifty));
    assert!(
        of_bank
            .map(|day| day.day())
            .eq(listed.days.iter().map(FreeDay::day))
    );
    let spots: Vec<Date> = free_spots(Index::Nifty, &held, &trading(&held))
        .iter()
        .map(|spot| spot.date())
        .collect();
    assert_eq!(spots, free);
}

#[test]
fn a_day_after_the_last_unseen_one_is_free_and_judged_by_nothing() {
    let days = [
        date!(2026 - 08 - 31),
        date!(2026 - 09 - 01),
        date!(2026 - 12 - 24),
        date!(2026 - 12 - 28),
        date!(2026 - 12 - 29),
    ];
    let held = calendar(&days);
    let same_day = |dates: &[Date]| dates.iter().map(|date| (*date, *date)).collect();
    let free = free_days(Index::Nifty, &held, &trading(&held), same_day);
    let dates = |listed: &Listing<FreeDay>| -> Vec<Date> {
        listed.days.iter().map(|free| free.day().date).collect()
    };
    assert_eq!(dates(&free), [days[0], days[3], days[4]]);
    let before = free.left_out.clone();
    let judged = judged_days(free);
    assert_eq!(dates(&judged), [days[0]]);
    let named = judged.left_out.iter().filter(|out| !before.contains(out));
    let named: Vec<(Date, LeftOut)> = named.copied().collect();
    let never = [days[3], days[4]].map(|date| (date, LeftOut::NeverJudged));
    assert_eq!(named, never);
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
    let holidays = [
        holiday(date!(2020 - 02 - 01), DayKind::FullSession),
        holiday(date!(2021 - 11 - 04), DayKind::Holiday),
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

const LAST_WEEK: [Date; 4] = [
    date!(2020 - 12 - 28),
    date!(2020 - 12 - 29),
    date!(2020 - 12 - 30),
    date!(2020 - 12 - 31),
];

#[test]
fn a_trading_day_without_a_file_is_named_and_no_day_is_counted_across_it() {
    let [monday, tuesday, wednesday, thursday] = LAST_WEEK;
    let held = calendar(&[monday, tuesday, thursday]);
    let gone = TradingDays::held(&held, Exchange::Nse, &[]);
    let listing = free_days(Index::Nifty, &held, &gone, one_expiry(thursday));
    assert_eq!(
        left_out(&listing),
        [
            (monday, "path_not_held"),
            (tuesday, "path_not_held"),
            (wednesday, "day_not_held"),
        ]
    );
    let left: Vec<(Date, usize)> = listing
        .days
        .iter()
        .map(|day| (day.day().date, day.day().days_left))
        .collect();
    assert_eq!(left, [(thursday, 0)]);
    assert_eq!((gone.before(thursday), gone.after(tuesday)), (None, None));
    assert_eq!(gone.before(tuesday), Some(monday));
    let closed = [holiday(wednesday, DayKind::Holiday)];
    let shut = TradingDays::held(&held, Exchange::Nse, &closed);
    let listing = free_days(Index::Nifty, &held, &shut, one_expiry(thursday));
    assert_eq!(left_out(&listing), []);
    assert_eq!(listing.days[1].day().days_left, 1);
    assert_eq!(shut.before(thursday), Some(tuesday));
}

#[test]
fn a_trading_day_whose_options_alone_are_not_held_is_named_and_its_neighbours_stay_as_they_were() {
    let [monday, tuesday, wednesday, thursday] = LAST_WEEK;
    let whole = calendar(&LAST_WEEK);
    let mut without = whole.clone();
    without.days[2].chain = false;
    let listing = free_days(
        Index::Nifty,
        &without,
        &trading(&without),
        one_expiry(thursday),
    );
    assert_eq!(left_out(&listing), [(wednesday, "day_not_held")]);
    let left: Vec<(Date, usize)> = listing
        .days
        .iter()
        .map(|day| (day.day().date, day.day().days_left))
        .collect();
    assert_eq!(left, [(monday, 3), (tuesday, 2), (thursday, 0)]);
}

#[test]
fn a_locked_day_without_a_file_is_not_named_among_the_free_ones() {
    let held = calendar(&[
        date!(2023 - 12 - 28),
        date!(2024 - 01 - 02),
        date!(2025 - 01 - 01),
    ]);
    let gone = TradingDays::held(&held, Exchange::Nse, &[]);
    let listing = free_days(Index::Nifty, &held, &gone, |_| BTreeMap::new());
    assert_eq!(
        left_out(&listing),
        [
            (date!(2023 - 12 - 28), "no_expiry"),
            (date!(2023 - 12 - 29), "day_not_held"),
            (date!(2025 - 01 - 01), "no_expiry"),
        ]
    );
}

#[test]
fn an_option_file_of_a_day_the_index_is_not_held_on_is_no_holiday_s() {
    let index = calendar(&LAST_WEEK[..2]);
    let gone = TradingDays::held(&index, Exchange::Nse, &[]);
    let options = calendar(&LAST_WEEK);
    let listing = free_days(Index::Nifty, &options, &gone, one_expiry(LAST_WEEK[1]));
    assert_eq!(
        left_out(&listing),
        [
            (LAST_WEEK[2], "day_not_held"),
            (LAST_WEEK[3], "day_not_held")
        ]
    );
}

#[test]
fn the_days_go_on_to_a_named_one_by_the_calendar_of_holidays() {
    let index = calendar(&[date!(2026 - 08 - 28), date!(2026 - 08 - 31)]);
    let shut = HolidayRow {
        date: date!(2026 - 09 - 02),
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    let held = TradingDays::held(&index, Exchange::Nse, &[shut]);
    let on = held.going_on(date!(2026 - 09 - 07));
    let later: Vec<u8> = on.dates()[2..].iter().map(|date| date.day()).collect();
    assert_eq!(later, [1, 3, 4, 7]);
    assert_eq!(
        on.before(date!(2026 - 09 - 03)),
        Some(date!(2026 - 09 - 01))
    );
    assert_eq!(held.going_on(date!(2026 - 08 - 31)), held);
    let into_a_year_without_a_list = held.going_on(date!(2027 - 01 - 05));
    let last = into_a_year_without_a_list.dates().last();
    assert_eq!(last, Some(&date!(2026 - 12 - 31)));
}
