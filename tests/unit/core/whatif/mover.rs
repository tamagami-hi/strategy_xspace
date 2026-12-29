use super::*;
use crate::whatif::behind::tests::{VIX, World, left, made_day};
use crate::whatif::paths::tests::{Drawn, drawn};
use crate::whatif::walk::tests::{A_MINUTE, Bell, OPENS};
use time::macros::date;

pub(crate) const WEIGHT: f64 = 0.1;

pub(crate) fn day_of(date: Date, logs: &[f64]) -> Vec<MoverMinute> {
    let rows = logs.iter().zip(OPENS..).map(|(log, minute)| MoverMinute {
        date,
        minute,
        weight: Some(WEIGHT),
        level: Some(80_000.0 * log.exp()),
    });
    rows.collect()
}

pub(crate) fn beside(world: &World, own: f64, bell: &mut Bell) -> Vec<MoverMinute> {
    let days = world.days.iter().flat_map(|day| {
        let mut logs = vec![0.0];
        for two in day.logs.windows(2) {
            let step = two[1] - two[0] + own * VIX / 100.0 * A_MINUTE * bell.drawn();
            logs.push(logs.last().unwrap() + step);
        }
        day_of(day.day.date, &logs)
    });
    days.collect()
}

pub(crate) fn lively() -> Drawn {
    drawn(|at, bell| {
        let day = left(date!(2022 - 01 - 03), date!(2022 - 01 - 04), 1);
        let wild = [0.7, 1.0, 1.4][at % 3];
        Some(made_day(day, bell, (wild, 0.0, 0.1)))
    })
}

fn world() -> World {
    lively().world
}

#[test]
fn a_share_twice_as_large_as_the_index_is_told_so_from_the_days_before_alone() {
    let world = world();
    let twice = |by: f64| -> Vec<MoverMinute> {
        let days = world.days.iter().flat_map(|day| {
            let logs: Vec<f64> = day
                .logs
                .iter()
                .map(|log| by * (log - day.logs[0]))
                .collect();
            day_of(day.day.date, &logs)
        });
        days.collect()
    };
    let (table, dates) = (world.table(), world.days.iter().map(|day| day.day.date));
    let dates: Vec<Date> = dates.collect();
    let mut rows = twice(2.0);
    let mover = Mover::of("A", &rows, &table);
    let of = |mover: &Mover, at: usize| mover.relative_size(dates[at]);
    assert!((of(&mover, 40).unwrap() - 2.0).abs() < 1e-3);
    assert_eq!((of(&mover, 13), of(&mover, 14).is_some()), (None, true));
    let later = twice(5.0).into_iter().filter(|row| row.date >= dates[40]);
    rows.retain(|row| row.date < dates[40]);
    rows.extend(later);
    let changed = Mover::of("A", &rows, &table);
    assert_eq!(of(&changed, 40), of(&mover, 40));
    assert!(of(&changed, 41).unwrap() > 2.1);
    for row in rows.iter_mut().filter(|row| row.date >= dates[52]) {
        row.level = None;
    }
    let gone = Mover::of("A", &rows, &table);
    assert_eq!((of(&gone, 58).is_some(), of(&gone, 59)), (true, None));
}

#[test]
fn a_move_is_read_between_two_minutes_and_is_unknown_where_one_is() {
    let world = world();
    let date = world.days[3].day.date;
    let logs: Vec<f64> = (0..=375).map(|at| f64::from(at) * 1e-4).collect();
    let mut rows = day_of(date, &logs);
    rows[90].level = None;
    let mover = Mover::of("A", &rows, &world.table());
    let moved = mover.moved(date, (30, 89)).unwrap();
    assert!((moved - 0.0059).abs() < 1e-7, "{moved}");
    assert_eq!(mover.moved(date, (30, 90)), None);
    assert_eq!(mover.moved(date, (330, 376)), None);
    assert_eq!(mover.weight(date), Some(WEIGHT));
    assert_eq!(mover.weight(world.days[4].day.date), None);
}

#[test]
fn a_running_day_without_a_row_of_its_own_takes_the_last_list_and_a_day_with_one_its_own() {
    let world = world();
    let rows = beside(&world, 0.5, &mut Bell::new(3));
    let held = Mover::of("A", &rows, &world.table());
    let last = world.days.last().unwrap().day.date;
    let today = last.next_day().unwrap();
    assert_eq!(held.weight(today), None);
    let listed = |date: Date| WeightLists::of([(date, "A".to_string(), 0.2)]);
    let running = held.clone().by_the_lists(&Arc::new(listed(last)));
    assert_eq!(running.weight(today), Some(0.2));
    assert_eq!(running.weight(last), Some(WEIGHT));
    assert_eq!(running.relative_size(today), held.relative_size(today));
    assert!(running.relative_size(today).is_some());
    let of_today = held.by_the_lists(&Arc::new(listed(today)));
    assert_eq!(of_today.weight(today), None);
}
