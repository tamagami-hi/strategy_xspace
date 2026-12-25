use super::*;
use crate::whatif::days::Day;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::make::tests::small;
use time::macros::date;

fn dates() -> Vec<Date> {
    let mut dates = weekdays(date!(2019 - 03 - 04), 25);
    dates.retain(|date| *date != date!(2019 - 03 - 21));
    dates
}

fn read(held: &Held) -> (Vec<Evening>, Vec<Morning>) {
    let read = |day: &Day| Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
    let days: Vec<Judged> = held.market.days().iter().map(read).collect();
    let evenings: Vec<Evening> = days.iter().filter_map(evening).collect();
    let mornings: Vec<Morning> = days.iter().filter_map(morning).collect();
    assert_eq!(mornings.len(), days.len());
    (evenings, mornings)
}

fn of(held: &Held) -> Vec<Night> {
    let (evenings, mornings) = read(held);
    nights(&evenings, &mornings, &held.trading, &small())
}

fn market() -> Held {
    let truth = Truth::Height {
        fall: 1.4,
        rise: 0.8,
    };
    Held::of(Market::of(truth, dates()))
}

#[test]
fn a_night_before_a_day_of_another_expiry_is_no_night_of_the_option() {
    let held = market();
    let nights = of(&held);
    let expected: Vec<(Date, Date)> = held
        .market
        .dates
        .chunks(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    let found: Vec<(Date, Date)> = nights
        .iter()
        .map(|night| (night.date, night.next))
        .collect();
    assert_eq!(found, expected);
    assert!(nights.iter().all(|night| night.days_left == 1));
    let (evenings, mut mornings) = read(&held);
    mornings[1].day.expiry = held.market.dates[3];
    let without = super::nights(&evenings, &mornings, &held.trading, &small());
    assert_eq!(without, nights[1..]);
}

#[test]
fn a_weekend_a_holiday_and_an_ordinary_night_go_to_their_own_kinds() {
    let nights = of(&market());
    let kind = |date: Date| {
        let night = nights.iter().find(|night| night.date == date);
        night.map(|night| night.kind)
    };
    assert_eq!(kind(date!(2019 - 03 - 04)), Some(NightKind::Ordinary));
    assert_eq!(kind(date!(2019 - 03 - 08)), Some(NightKind::Weekend));
    assert_eq!(kind(date!(2019 - 03 - 20)), Some(NightKind::Holiday));
}

#[test]
fn a_night_s_move_runs_from_the_last_minute_to_09_20_and_its_dial_comes_back() {
    let held = market();
    let nights = of(&held);
    let first = &nights[0];
    let close = held.market.index(first.date).last().unwrap().1;
    let next = held.market.index(first.next);
    let (open, _) = next.within(0, u64::MAX).next().unwrap();
    let at_09_20 = next.at(open + 240).unwrap();
    assert!((first.movement - (at_09_20 / close).ln()).abs() < 1e-12);
    assert_eq!(first.way, Way::of(close, at_09_20));
    assert!((first.usual_days - first.movement.abs() / first.height).abs() < 1e-12);
    assert!(first.options >= 10);
    let report = nights_json(&nights, &small());
    let rows = report.as_array().unwrap();
    let row = |side: &str| {
        let found = rows
            .iter()
            .find(|row| row["kind"] == "ordinary" && row["side"] == side);
        found.unwrap()
    };
    for (side, truth) in [("rise", 1.4), ("fall", 0.8)] {
        let dial = row(side)["dial"].as_f64().unwrap();
        assert!((dial - truth).abs() < 0.45, "{}", row(side));
        assert!(row(side)["nights"].as_u64().unwrap() > 1);
        assert!(row(side)["dial_error"].as_f64() < row(side)["m"].as_f64());
    }
}

#[test]
fn a_night_finds_an_option_by_its_strike_when_the_list_of_strikes_moves() {
    let nights = |list_moves| {
        let market = market().market;
        of(&Held::of(Market {
            list_moves,
            strikes_a_side: 20,
            noise: 0.0,
            untraded_in: u64::MAX,
            ..market
        }))
    };
    let (still, moved) = (nights(0), nights(1));
    assert_eq!((still.len(), moved.len()), (12, 12));
    for (still, moved) in still.iter().zip(&moved) {
        assert_eq!(moved.options, still.options, "{}", still.date);
        for (moved, still) in moved.errors.iter().zip(&still.errors) {
            assert!((moved - still).abs() < 1e-9, "{moved} for {still}");
        }
    }
}

#[test]
fn every_night_has_a_line() {
    let nights = of(&market());
    let text = nights_csv(&nights);
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("date,next,kind,side,days_left,index_move,usual_days,height,height_next,options,m,k")
    );
    assert_eq!(lines.clone().count(), nights.len());
    let cells: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(
        cells[..5],
        ["2019-03-04", "2019-03-05", "ordinary", "rise", "1"]
    );
    assert_eq!(cells.len(), 12);
}
