use super::tests::{ONE, at_nothing, dial, key, small};
use super::*;
use crate::whatif::alone::Step;
use crate::whatif::form::{After, Way};
use crate::whatif::made::weekdays;
use time::Date;
use time::macros::date;

fn made_up(date: Date, falls: f32) -> DayCells {
    let key = key(After::Sixty, Group::OneLeft, Way::Fall);
    let nodes = small().nodes;
    let curve = nodes.iter().map(|node| (*node as f32 - falls).abs());
    let curve: Vec<f32> = curve.collect();
    let cell = Cell {
        key,
        step: Step {
            time: 0,
            drift: 0,
            bend: None,
        },
        curves: [curve.clone(), curve.clone(), curve],
        grown: Default::default(),
    };
    DayCells {
        date,
        vix: 12.0,
        cells: vec![cell],
    }
}

fn remembered_dial(days: &[DayCells], month: u8, memory: Memory) -> Option<f64> {
    let (times, numbers) = (at_nothing(2021), small());
    let making = Making {
        days,
        times: &times,
        numbers: &numbers,
        ranges: Ranges::Drawn,
        threads: 1,
    };
    let rule = making.month(month, (ONE, memory));
    let made = rule.at(ONE, key(After::Sixty, Group::OneLeft, Way::Fall))?;
    let [low, high] = made.ranges[0];
    assert!(low <= dial(made) && dial(made) <= high, "{made:?}");
    Some(dial(made))
}

#[test]
fn a_day_s_weight_halves_with_the_judged_days_after_it_and_all_alike_counts_heads() {
    let first = weekdays(date!(2020 - 03 - 02), 100);
    let days: Vec<DayCells> = first
        .iter()
        .enumerate()
        .map(|(at, date)| made_up(*date, if at < 70 { 0.0 } else { 2.0 }))
        .collect();
    let by = |memory| remembered_dial(&days, 1, memory).unwrap();
    assert_eq!(by(Memory::AllAlike), 0.0, "70 days against 30");
    let new_and_old = |half: f64| {
        let weight = |since: std::ops::Range<i32>| -> f64 {
            since
                .map(|since| 0.5_f64.powf(f64::from(since) / half))
                .sum()
        };
        (weight(0..30), weight(30..100))
    };
    for half in [125, 60] {
        let (new, old) = new_and_old(f64::from(half));
        let expected = if new > old { 2.0 } else { 0.0 };
        assert_eq!(by(Memory::Halving(half)), expected, "{half}: {new} {old}");
    }
    let (new, old) = new_and_old(25.0);
    assert!(new > old);
    assert_eq!(by(Memory::Halving(25)), 2.0);
    let gone = Memory::Halving(60);
    assert_eq!(gone.weight(0), 1.0);
    assert!((gone.weight(60) - 0.5).abs() < 1e-15 && (gone.weight(180) - 0.125).abs() < 1e-15);
    assert_eq!(Memory::AllAlike.weight(5_000), 1.0);
}

#[test]
fn a_rule_of_a_month_knows_the_days_before_that_month_and_no_other() {
    let mut days: Vec<DayCells> = weekdays(date!(2020 - 03 - 02), 5)
        .into_iter()
        .map(|date| made_up(date, 0.0))
        .collect();
    let february = weekdays(date!(2021 - 02 - 01), 20);
    days.extend(february.into_iter().map(|date| made_up(date, 2.0)));
    let by = |month| remembered_dial(&days, month, Memory::AllAlike);
    assert_eq!((by(1), by(2), by(3)), (Some(0.0), Some(0.0), Some(2.0)));
    assert_eq!(remembered_dial(&days[1..], 2, Memory::AllAlike), None);
    let (times, numbers) = (at_nothing(2021), small());
    let making = Making {
        days: &days,
        times: &times,
        numbers: &numbers,
        ranges: Ranges::None,
        threads: 1,
    };
    let alone = making.month(3, (ONE, Memory::AllAlike));
    assert!(Form::all().all(|form| {
        let made = Key::all().filter_map(|key| alone.at(form, key)).count();
        (made > 0) == (form == ONE)
    }));
}
