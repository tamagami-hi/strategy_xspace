use super::*;
use crate::whatif::spot::Minutes;
use crate::whatif::spot::tests::sessions;
use time::macros::date;

const SLOTS: usize = 75;
const LEAST: LeastDays = LeastDays {
    usual: 3,
    scored: 250,
    auctions: 2,
    nights: 1,
};
const NEAR: f64 = 1e-12;

fn day(date: Date, vix: f64, first: f64, others: f64, night: Option<(NightKind, f64)>) -> PastDay {
    let slots = std::iter::once(first)
        .chain(std::iter::repeat_n(others, SLOTS - 1))
        .map(Some)
        .collect();
    PastDay {
        date,
        vix,
        night,
        slots,
        averaging_opens: Vec::new(),
        auction: None,
    }
}

pub(crate) fn three() -> Vec<PastDay> {
    vec![
        day(
            date!(2023 - 02 - 27),
            10.0,
            0.001,
            0.001,
            Some((NightKind::Weekend, 0.01)),
        ),
        day(
            date!(2023 - 02 - 28),
            20.0,
            0.002,
            0.002,
            Some((NightKind::Ordinary, 0.01)),
        ),
        day(
            date!(2023 - 03 - 01),
            10.0,
            0.003,
            0.001,
            Some((NightKind::Ordinary, 0.005)),
        ),
    ]
}

const FIRST: f64 = 11.0 / 3.0;
const NIGHT: f64 = 25.0;
const USUAL: f64 = FIRST + 74.0 + NIGHT;

pub(crate) fn clock(rows: Vec<PastDay>, days: &[Date]) -> Result<Clock, NoClock> {
    Clock::for_day(&Past::new(rows, LEAST), days, Index::Nifty, &sessions())
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < NEAR, "{found} for {expected}");
}

#[test]
fn a_slot_weighs_its_mean_squared_move_over_vix_and_a_usual_day_is_worth_one() {
    let days = [
        date!(2023 - 03 - 02),
        date!(2023 - 03 - 03),
        date!(2023 - 03 - 06),
    ];
    let clock = clock(three(), &days).unwrap();
    let open = |date| unix_second(date, time!(9:15));
    near(
        clock.between(open(days[0]), open(days[0]) + SLOT),
        FIRST / USUAL,
    );
    near(
        clock.between(open(days[0]) + SLOT, open(days[0]) + SLOT + 2 * MINUTE),
        0.4 / USUAL,
    );
    near(clock.between(open(days[0]), open(days[1])), 1.0);
    near(
        clock.between(unix_second(days[1], time!(15:30)), open(days[2])),
        100.0 / USUAL,
    );
}

#[test]
fn an_averaging_window_whose_minutes_weigh_the_same_counts_a_third_of_its_clock() {
    let expiry = date!(2023 - 03 - 02);
    let clock = clock(three(), &[expiry]).unwrap();
    let at = |time| clock.left(unix_second(expiry, time));
    near(at(time!(15:00)), 6.0 / 3.0 / USUAL);
    near(at(time!(14:30)), (6.0 + 6.0 / 3.0) / USUAL);
    near(at(time!(15:15)), 3.0 / 3.0 / USUAL);
    near(at(time!(15:30)), 0.0);
    near(
        clock.between(
            unix_second(expiry, time!(15:00)),
            unix_second(expiry, time!(15:30)),
        ),
        6.0 / USUAL,
    );
}

fn first_of_the_window(times: f64) -> Vec<PastDay> {
    let heavy = three().into_iter().map(|mut day| {
        day.slots[SLOTS - 6] = day.slots[SLOTS - 6].map(|slot| times.sqrt() * slot);
        day
    });
    heavy.collect()
}

#[test]
fn a_move_in_the_averaging_window_counts_for_what_is_still_to_be_averaged() {
    let expiry = date!(2023 - 03 - 02);
    let clock = clock(first_of_the_window(4.0), &[expiry]).unwrap();
    let usual = USUAL + 3.0;
    let at = |time| clock.left(unix_second(expiry, time)) * usual;
    let ahead = (4.0 * 91.0 + 61.0 + 37.0 + 19.0 + 7.0 + 1.0) / 108.0;
    near(at(time!(15:00)), ahead);
    near(at(time!(14:59:59)), 1.0 / 300.0 + ahead);
    near(at(time!(14:30)), 6.0 + ahead);
    near(
        at(time!(15:02:30)),
        (4.0 * (166.375 - 125.0) + 125.0) / 90.75,
    );
    near(at(time!(15:05)), 5.0 / 3.0);
    near(at(time!(15:15)), 1.0);
    let window = [time!(15:00), time!(15:30)].map(|time| unix_second(expiry, time));
    near(clock.between(window[0], window[1]) * usual, 9.0);
}

#[test]
fn the_window_s_clock_is_the_spread_of_the_mean_that_is_still_to_come_second_by_second() {
    let expiry = date!(2023 - 03 - 02);
    let ends = unix_second(expiry, time!(15:30));
    for (times, share) in [(1.0, 1.0 / 3.0), (7.0, 0.588), (1e6, 0.843)] {
        let clock = clock(first_of_the_window(times), &[expiry]).unwrap();
        let counted = |now: u64| {
            let steps = (now..ends).map(|second| {
                let still = (ends - second) as f64 - 0.5;
                clock.between(second, second + 1) * (still / (ends - now) as f64).powi(2)
            });
            steps.sum::<f64>()
        };
        let opens = unix_second(expiry, time!(15:00));
        for now in [opens, opens + 90, opens + 300, opens + 1_500] {
            let (left, by_seconds) = (clock.left(now), counted(now));
            assert!((left / by_seconds - 1.0).abs() < 1e-5, "{times} {now}");
        }
        let counts = clock.left(opens) / clock.between(opens, ends);
        assert!((counts - share).abs() < 1e-3, "{counts} for {share}");
    }
}

pub(crate) fn auctioned(moves: [Option<f64>; 3]) -> Vec<PastDay> {
    let rows = three().into_iter().zip(moves);
    rows.map(|(row, auction)| PastDay { auction, ..row })
        .collect()
}

const AUCTION: f64 = 62.5;

#[test]
fn the_closing_auction_is_one_slot_with_a_weight_of_its_own_and_an_expiry_settles_at_its_end() {
    let days = [date!(2026 - 08 - 04), date!(2026 - 08 - 05)];
    let past = auctioned([Some(0.01), Some(0.01), None]);
    let clock = clock(past, &days).unwrap();
    let usual = FIRST + 71.0 + AUCTION + NIGHT;
    let at = |time| unix_second(days[1], time);
    near(clock.left(at(time!(15:00))), (3.0 + AUCTION) / usual);
    near(clock.left(at(time!(15:15))), AUCTION / usual);
    near(clock.left(at(time!(15:25))), AUCTION / 3.0 / usual);
    near(clock.left(at(time!(15:30))), 0.0);
    near(clock.left(at(time!(15:35))), 0.0);
    assert_eq!((clock.window(), clock.settles()), (None, at(time!(15:30))));
    let evening = unix_second(days[0], time!(15:30));
    near(clock.between(evening, at(time!(9:15))), NIGHT / usual);
    near(
        clock.between(unix_second(days[0], time!(9:15)), at(time!(9:15))),
        1.0,
    );
}

#[test]
fn a_clock_with_an_auction_ahead_needs_enough_auction_days_before_it() {
    let one = || auctioned([Some(0.01), None, None]);
    let none = Err(NoClock::FewAuctions);
    assert_eq!(clock(one(), &[date!(2026 - 08 - 04)]), none);
    let into_august = [date!(2026 - 07 - 31), date!(2026 - 08 - 03)];
    let weekend = |rows: Vec<PastDay>| clock(rows, &into_august);
    assert_eq!(weekend(one()), none);
    assert!(weekend(auctioned([Some(0.01); 3])).is_ok());
    for usual in [date!(2026 - 07 - 31), date!(2026 - 12 - 07)] {
        assert!(clock(three(), &[usual]).is_ok(), "{usual} has no auction");
    }
    let past = |rows| Past::new(rows, LEAST);
    let august = date!(2026 - 08 - 04);
    assert_eq!(past(one()).knows(august), Err(NoClock::FewAuctions));
    assert_eq!(past(one()).knows(date!(2026 - 07 - 31)), Ok(()));
    assert_eq!(past(auctioned([Some(0.01); 3])).knows(august), Ok(()));
}

#[test]
fn a_day_s_auction_is_the_move_from_the_index_s_last_minute_to_the_value_it_sets() {
    let date = date!(2026 - 08 - 04);
    let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
    let of = |last: u64| {
        let minutes = (1..=last).map(|minute| {
            let price = match minute {
                ..374 => 100.0,
                _ => 100.3,
            };
            (hours.open + minute * MINUTE, price)
        });
        let minutes = Minutes::made([(hours.open, 100.0)], minutes);
        PastDay::of(date, hours, &minutes, 12.0, None)
    };
    assert_eq!(of(375).slots.len(), 72);
    near(of(375).auction.unwrap(), 1.003_f64.ln());
    assert_eq!(of(370).auction, None, "a value that is not held is unknown");
}

#[test]
fn the_day_itself_and_every_later_one_change_nothing() {
    let start = date!(2023 - 03 - 02);
    let alone = clock(three(), &[start]).unwrap();
    let mut more = three();
    more.push(day(
        start,
        10.0,
        0.05,
        0.05,
        Some((NightKind::Ordinary, 0.2)),
    ));
    more.push(day(date!(2023 - 03 - 03), 10.0, 0.07, 0.01, None));
    assert_eq!(clock(more, &[start]).unwrap(), alone);
}

#[test]
fn too_few_days_an_unseen_night_and_a_date_without_hours_are_no_clock() {
    let start = date!(2023 - 03 - 02);
    assert_eq!(
        clock(three(), &[date!(2023 - 03 - 01)]),
        Err(NoClock::FewDays)
    );
    let over_a_holiday = [start, date!(2023 - 03 - 08)];
    assert_eq!(clock(three(), &over_a_holiday), Err(NoClock::FewNights));
    let past = Past::new(three(), LEAST);
    assert_eq!(
        Clock::for_day(&past, &[start], Index::Nifty, &[]),
        Err(NoClock::NoHours)
    );
    let mut unknown = three();
    for row in &mut unknown {
        row.slots[40] = None;
    }
    assert_eq!(clock(unknown, &[start]), Err(NoClock::NoSlot));
}

#[test]
fn a_night_on_the_way_needs_enough_nights_of_its_kind_before_it() {
    let least = LeastDays { nights: 2, ..LEAST };
    let past = Past::new(three(), least);
    let clock = |days: &[Date]| Clock::for_day(&past, days, Index::Nifty, &sessions());
    let [thursday, friday] = [date!(2023 - 03 - 02), date!(2023 - 03 - 03)];
    assert!(clock(&[thursday, friday]).is_ok(), "two ordinary nights");
    let monday = date!(2023 - 03 - 06);
    let one_weekend = clock(&[thursday, friday, monday]).unwrap_err();
    assert_eq!(one_weekend, NoClock::FewNights);
    assert_eq!(one_weekend.name(), "no_night_weight");
    let every = Past::new(three(), LeastDays { nights: 3, ..LEAST });
    let alone = Clock::for_day(&every, &[thursday], Index::Nifty, &sessions());
    assert_eq!(alone, Err(NoClock::FewNights), "a usual day holds a night");
}

#[test]
fn a_night_is_ordinary_a_weekend_or_a_holiday_by_the_days_between() {
    let kind = NightKind::between;
    assert_eq!(
        kind(date!(2023 - 03 - 01), date!(2023 - 03 - 02)),
        NightKind::Ordinary
    );
    assert_eq!(
        kind(date!(2023 - 03 - 03), date!(2023 - 03 - 06)),
        NightKind::Weekend
    );
    assert_eq!(
        kind(date!(2023 - 03 - 06), date!(2023 - 03 - 08)),
        NightKind::Holiday
    );
    assert_eq!(
        kind(date!(2023 - 03 - 02), date!(2023 - 03 - 07)),
        NightKind::Holiday
    );
    assert_eq!(
        kind(date!(2020 - 01 - 31), date!(2020 - 02 - 01)),
        NightKind::Ordinary
    );
}

#[test]
fn a_past_day_keeps_the_moves_it_knows_and_no_others() {
    let date = date!(2023 - 03 - 02);
    let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
    let price = |minute: u64| 100.0 * (1.0 + 0.0001 * minute as f64);
    let minutes = Minutes::made(
        [(hours.open, 100.0)],
        (1..=375)
            .filter(|minute| *minute != 10)
            .map(|minute| (hours.open + minute * MINUTE, price(minute))),
    );
    let past = PastDay::of(
        date,
        hours,
        &minutes,
        12.0,
        Some((date!(2023 - 03 - 01), 99.0)),
    );
    assert_eq!((past.slots.len(), past.auction), (SLOTS, None));
    near(past.slots[0].unwrap(), (price(5) / 100.0).ln());
    assert_eq!((past.slots[1], past.slots[2]), (None, None));
    near(past.slots[3].unwrap(), (price(20) / price(15)).ln());
    let (kind, gap) = past.night.unwrap();
    assert_eq!(kind, NightKind::Ordinary);
    near(gap, (100.0_f64 / 99.0).ln());
}

#[test]
fn the_move_kept_is_the_root_of_what_the_clock_leaves_and_runs_on_from_step_to_step() {
    let days = [date!(2023 - 03 - 02), date!(2023 - 03 - 03)];
    let clock = clock(three(), &days).unwrap();
    let at = |day: usize, time| unix_second(days[day], time);
    let [first, evening, morning] = [at(0, time!(10:00)), at(0, time!(15:30)), at(1, time!(9:15))];
    let left = |second| clock.left(second);
    near(
        clock.move_kept(first, evening).powi(2),
        left(evening) / left(first),
    );
    let two = clock.move_kept(first, evening) * clock.move_kept(evening, morning);
    near(two, clock.move_kept(first, morning));
    near(clock.move_kept(first, first), 1.0);
}

#[test]
fn inside_the_settlement_s_mean_only_the_part_still_open_can_move() {
    let expiry = date!(2023 - 03 - 02);
    let clock = clock(three(), &[expiry]).unwrap();
    let at = |time| unix_second(expiry, time);
    let [opens, half, ends] = [time!(15:00), time!(15:15), time!(15:30)].map(at);
    let kept = clock.move_kept(opens, half);
    near(kept.powi(2), 0.25 * clock.left(half) / clock.left(opens));
    near(clock.move_kept(opens, ends), 0.0);
    near(clock.move_kept(ends, ends + 600), 1.0);
    let noon = at(time!(12:00));
    near(
        clock.move_kept(noon, opens) * kept,
        clock.move_kept(noon, half),
    );
}
