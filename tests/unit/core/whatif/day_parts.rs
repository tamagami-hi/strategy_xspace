use super::*;
use crate::candles::chain::ChainFrame;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::bends_beside::{Out, beside};
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::made::{Held, Market};
use crate::whatif::rules::Alone;

struct One(f64);

impl Dialled for One {
    fn shape(&self) -> Shape {
        Shape::Height
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        Some(Alone::NOTHING)
    }

    fn dial(&self, _: Key) -> Option<Dial> {
        Some(Dial::One { dial: self.0 })
    }
}

fn expiry_days() -> Vec<Judged> {
    let mut days = judged(Market {
        uneven: 0.8,
        ..market(0.0, 0.0)
    });
    days.retain(|day| day.day.days_left == 0);
    days
}

fn sums(cells: impl Iterator<Item = Told>) -> Told {
    let mut all = Told::default();
    cells.for_each(|told| all.add(&told));
    all
}

#[test]
fn the_parts_of_an_expiry_day_add_up_to_its_single_predictions_further_out() {
    let days = expiry_days();
    assert!(days.len() > 3);
    for day in &days {
        let found = day_parts(day, 300, [&One(1.0), &One(2.5)]);
        let places = beside(day, 300, [&One(1.0), &One(2.5)]).places;
        for after in OF_THE_CONDITION {
            let of = |place: &&Place| place.1 == after;
            let mine = sums(found.iter().filter(|(at, _)| of(at)).map(|(_, told)| *told));
            let theirs = places
                .iter()
                .filter(|(at, _)| at.0 == Out::Further && at.2 == after);
            let (mut options, mut rupees) = (0, [0.0; 2]);
            for (_, missing) in theirs {
                options += missing.options;
                rupees = [rupees[0] + missing.rupees[0], rupees[1] + missing.rupees[1]];
            }
            assert!(options > 0);
            assert_eq!(mine.options, options);
            for (mine, theirs) in mine.off_by.into_iter().zip(rupees) {
                assert!((mine - theirs).abs() < 1e-6, "{mine} {theirs}");
            }
        }
    }
}

#[test]
fn what_is_settled_at_the_end_of_an_interval_stands_in_no_part() {
    let held = Held::of(market(0.0, 0.0));
    let expiry = held
        .market
        .days()
        .into_iter()
        .find(|day| day.days_left == 0);
    let expiry = expiry.unwrap();
    let mut frames = held.market.frames(&expiry);
    let read = |frames: &[ChainFrame]| Judged::read(expiry, frames, &held.known()).unwrap();
    let before = day_parts(&read(&frames), 300, [&One(1.0), &One(2.5)]);
    let traded = frames[200].calls.iter().max_by_key(|cell| cell.volume);
    let traded = *traded.unwrap();
    let last = frames.last_mut().unwrap();
    last.calls.fill(traded);
    last.puts.fill(traded);
    let day = read(&frames);
    let mut settled = 0;
    day.each_pair(300, &mut Missed::new(), |pair| {
        let far = pair.contracts.iter();
        let far = far.filter(|held| Distance::of(held.distance) == Distance::Far);
        if pair.ahead.is_settled() && LENGTHS.contains(&pair.key.after) {
            settled += far.count();
        }
    });
    assert!(settled > 0);
    assert_eq!(day_parts(&day, 300, [&One(1.0), &One(2.5)]), before);
}

#[test]
fn an_interval_belongs_to_the_part_it_starts_in_up_to_and_with_each_hour_named() {
    let day = &expiry_days()[0];
    let at = |time| Starts::of(day, unix_second(day.day.date, time));
    assert_eq!(at(time!(9:20)), Some(Starts::Morning));
    assert_eq!(at(time!(11:20)), Some(Starts::Morning));
    assert_eq!(at(time!(11:25)), Some(Starts::Midday));
    assert_eq!(at(time!(13:25)), Some(Starts::Midday));
    assert_eq!(at(time!(13:30)), Some(Starts::Afternoon));
    assert_eq!(at(time!(14:50)), Some(Starts::Afternoon));
    assert_eq!(at(time!(14:55)), None);
    let found = day_parts(day, 300, [&One(1.0), &One(1.0)]);
    let late = |after| (found.keys()).any(|place| place.0 == Starts::Afternoon && place.1 == after);
    assert!(late(After::Fifteen) && late(After::Sixty));
}

#[test]
fn the_size_of_a_move_has_three_cells_a_side() {
    let of = [0.0, 0.0024, 0.0025, 0.005, 0.0051].map(Size::of);
    let expected = [
        Size::Small,
        Size::Small,
        Size::Middle,
        Size::Middle,
        Size::Large,
    ];
    assert_eq!(of, expected);
    assert_eq!(Size::of(-0.0051), Size::Large);
}

#[test]
fn the_day_before_has_no_part_and_what_is_left_over_is_the_real_price_less_the_told_one() {
    let days = judged(market(0.0, 0.0));
    let before = days.iter().find(|day| day.day.days_left == 1).unwrap();
    assert!(day_parts(before, 300, [&One(1.0), &One(1.0)]).is_empty());
    let expiry = days.iter().find(|day| day.day.days_left == 0).unwrap();
    let found = day_parts(expiry, 300, [&One(1.0), &One(40.0)]);
    let falls = found.iter().filter(|(place, _)| place.2 == Way::Fall);
    let rises = found.iter().filter(|(place, _)| place.2 == Way::Rise);
    for (told, sign) in [
        (sums(falls.map(|(_, told)| *told)), -1.0),
        (sums(rises.map(|(_, told)| *told)), 1.0),
    ] {
        if told.options == 0 {
            continue;
        }
        let left = told.left_over[1];
        assert!(left * sign > 0.0, "a rule that answers too much: {told:?}");
        assert!(told.off_by[0] < 0.2 * told.off_by[1], "{told:?}");
    }
}

#[test]
fn the_two_tables_hold_the_same_options_and_count_a_day_once() {
    let days = expiry_days();
    let parts: Vec<DayParts> = days
        .iter()
        .map(|day| day_parts(day, 300, [&One(1.0), &One(2.5)]))
        .collect();
    let told = day_parts_json(&parts);
    let by_part = told["by_part_of_the_day"].as_array().unwrap();
    let by_move = told["by_how_far_the_index_moved"].as_array().unwrap();
    assert_eq!((by_part.len(), by_move.len()), (12, 72));
    let mut cells_used = 0;
    for row in by_part {
        let same = |cell: &&Value| cell["starts"] == row["starts"] && cell["after"] == row["after"];
        let cells: Vec<&Value> = by_move.iter().filter(same).collect();
        assert_eq!(cells.len(), 6);
        let options = cells.iter().map(|cell| cell["options"].as_u64().unwrap());
        assert_eq!(options.sum::<u64>(), row["options"].as_u64().unwrap());
        let filled = cells.iter().filter(|cell| cell["options"] != 0);
        cells_used = cells_used.max(filled.count());
        assert!(row["days"].as_u64().unwrap() <= days.len() as u64);
        let weighed = |cell: &Value, name: &str| {
            let options = cell["options"].as_f64().unwrap();
            options * cell[name]["new"].as_f64().unwrap_or(0.0)
        };
        for name in ["left_over", "off_by"] {
            let sum: f64 = cells.iter().map(|cell| weighed(cell, name)).sum();
            assert!((sum - weighed(row, name)).abs() < 1e-6, "{name}");
        }
    }
    assert!(cells_used > 2, "the moves fall into several cells");
    let of = |after: &str| {
        let row = by_part.iter().find(|row| row["after"] == after).unwrap();
        row["options"].as_u64().unwrap()
    };
    assert_eq!(of("60_and_135"), of("60") + of("135"));
    assert_eq!(by_part[0]["days"], days.len());
    assert_eq!(
        day_parts_json(&[])["by_part_of_the_day"][0]["off_by"]["new"],
        Value::Null
    );
}
