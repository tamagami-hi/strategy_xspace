use super::*;
use crate::live::day::DayOf;
use crate::live::recorder::Recorder;
use crate::live::support::*;

fn recorded() -> Minute {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 61), EXPIRY));
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let mut minutes = recorder.read_on(open() + 61).unwrap();
    let of: DayOf = *recorder.day().unwrap();
    assert_eq!(minutes[0].ends, of.open + 60);
    minutes.remove(0)
}

fn minute(index: i64, options: &[(i64, Option<i64>, Option<i64>)]) -> Minute {
    Minute {
        index: Some(index),
        vix: Some(1_250),
        strikes: options.iter().map(|of| of.0).collect(),
        calls: options.iter().map(|of| of.1).collect(),
        puts: options.iter().map(|of| of.2).collect(),
        ..recorded()
    }
}

#[test]
fn a_minute_beside_itself_is_the_same_in_every_price() {
    let recorded = recorded();
    let traded = recorded
        .calls
        .iter()
        .chain(&recorded.puts)
        .flatten()
        .count();
    let mut found = Apart::default();
    found.add(&recorded, &recorded);
    let same = Apart {
        same: 2 + traded,
        ..Apart::default()
    };
    assert!(traded > 0);
    assert_eq!(found, same);
}

#[test]
fn every_price_is_counted_once_by_how_many_ticks_it_lies_away() {
    let at = [2_450_000, 2_455_000, 2_460_000];
    let used = [
        (at[0], Some(10_000), Some(5_000)),
        (at[1], Some(8_000), None),
        (at[2], Some(6_000), Some(9_000)),
    ];
    let archived = [
        (at[0], Some(10_005), Some(5_006)),
        (at[1], Some(8_025), Some(7_000)),
        (at[2], Some(6_026), None),
    ];
    let (used, archived) = (minute(2_455_010, &used), minute(2_455_010, &archived));
    let mut found = Apart::default();
    found.add(&used, &archived);
    let largest = Largest {
        of: PriceOf::Call,
        strike_paise: Some(at[2]),
        minute_ts: used.ends * 1_000,
        live_x100: 6_000,
        archive_x100: 6_026,
    };
    let expected = Apart {
        same: 2,
        within_one_tick: 1,
        within_five_ticks: 2,
        beyond: 1,
        on_one_side_only: 2,
        largest: Some(largest),
    };
    assert_eq!(found, expected);
    let mut the_other_way = Apart::default();
    the_other_way.add(&archived, &used);
    let counted = |of: &Apart| [of.same, of.within_one_tick, of.within_five_ticks, of.beyond];
    assert_eq!(counted(&the_other_way), counted(&expected));
    assert_eq!(the_other_way.on_one_side_only, 2);
}

#[test]
fn a_strike_that_one_side_does_not_list_is_on_one_side_only_and_the_largest_stays_through_the_minutes()
 {
    let first = minute(2_455_000, &[(2_455_000, Some(8_000), None)]);
    let wide = minute(2_455_900, &[(2_460_000, Some(8_000), None)]);
    let mut found = Apart::default();
    found.add(&first, &wide);
    assert_eq!(
        (found.same, found.beyond, found.on_one_side_only),
        (1, 1, 2)
    );
    let largest = found.largest.unwrap();
    assert_eq!((largest.of, largest.strike_paise), (PriceOf::Index, None));
    let near = minute(2_455_100, &[(2_455_000, Some(8_000), None)]);
    found.add(&first, &near);
    assert_eq!((found.same, found.beyond), (3, 2));
    assert_eq!(found.largest, Some(largest));
}
