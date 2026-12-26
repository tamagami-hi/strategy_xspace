use super::*;
use crate::whatif::bends::tests::{grows_as, judged, market};
use crate::whatif::decay::decay_of;
use crate::whatif::judge::Missed;
use crate::whatif::made::Market;
use time::Date;

const FURTHER_OUT: Strikes = Strikes::FurtherOut;
const NEAR_BY: Strikes = Strikes::AtTheMoney;

pub(crate) type Of<'a> = &'a dyn Fn(usize, Part, Strikes) -> [f64; 2];

pub(crate) fn days(of: Of<'_>) -> Vec<DecayOfDay> {
    let first = Date::from_ordinal_date(2023, 1).unwrap();
    let dates = std::iter::successors(Some(first), |date| date.next_day());
    let day = |(at, date): (usize, Date)| {
        let days_left = at % 2;
        let cells = |which: usize| {
            let parts = Part::judged(days_left).iter().copied();
            let parts = parts.filter(|part| part.is_by_day());
            let places = parts.flat_map(|part| Strikes::ALL.map(|strikes| (part, strikes)));
            let cell = |place: (Part, Strikes)| {
                let off_by = of(at / 2, place.0, place.1)[which];
                let sums = Sums {
                    options: 2,
                    time_value: 50.0,
                    errors: [10.0 * off_by, 9.0],
                    clock: [10.0, 10.0],
                    ..Sums::default()
                };
                (place, sums)
            };
            places.map(cell).collect::<Cells>()
        };
        DecayOfDay {
            date,
            days_left,
            parts: cells(0),
            with_drift: Cells::new(),
            still_hours: Cells::new(),
            on_the_same: cells(0),
            bent: cells(1),
            missed: Missed::new(),
        }
    };
    dates.take(80).enumerate().map(day).collect()
}

fn wide(at: usize) -> f64 {
    if at.is_multiple_of(2) { 0.1 } else { -0.1 }
}

pub(crate) fn helped(at: usize, part: Part, strikes: Strikes) -> [f64; 2] {
    match (ASKED.contains(&part), strikes) {
        (true, FURTHER_OUT) => [0.13 + wide(at), 0.03 + wide(at)],
        _ => [0.02 + wide(at), 0.01 + wide(at)],
    }
}

fn found(of: Of<'_>) -> InTime {
    in_time(&days(of), 200)
}

#[test]
fn the_number_passes_where_both_asked_parts_become_trusted_and_none_is_lost() {
    let found = found(&helped);
    assert_eq!(found.judged(), Judged::Passed);
    let named = |part: &Bent| (part.with.days_left, part.with.part, part.with.strikes);
    let places: Vec<(usize, Part, Strikes)> = found.parts.iter().map(named).collect();
    let expected = [
        (0, Part::Morning),
        (0, Part::Midday),
        (0, Part::Afternoon),
        (1, Part::Day),
    ];
    let expected = expected.map(|(left, part)| Strikes::ALL.map(|at| (left, part, at)));
    assert_eq!(places, expected.concat());
    let morning = &found.parts[1];
    assert_eq!((morning.nearer_in, morning.with.days), (Some(1.0), 40));
    let times = morning.times_the_gain().unwrap();
    assert!((times - 1.3).abs() < 1e-9, "{times}");
    let (days, off_by) = morning.years[&2023];
    assert_eq!(days, 40);
    assert!((off_by[0].unwrap() - 0.13).abs() < 1e-9);
    assert!((off_by[1].unwrap() - 0.03).abs() < 1e-9);
    assert_eq!(found.together.1, Some(1.0));
}

#[test]
fn it_fails_where_one_asked_part_stays_or_a_trusted_one_is_lost() {
    for (held, by) in [(Part::Morning, 0.11), (Part::Day, -0.12)] {
        let stays = |at: usize, part: Part, strikes: Strikes| match (part == held, strikes) {
            (true, FURTHER_OUT) => [0.13 + wide(at), by + wide(at)],
            _ => helped(at, part, strikes),
        };
        assert_eq!(found(&stays).judged(), Judged::Failed, "{held:?}");
    }
    for lost in [(Part::Midday, FURTHER_OUT), (Part::Morning, NEAR_BY)] {
        let loses = |at: usize, part: Part, strikes: Strikes| match (part, strikes) == lost {
            true => [0.02 + wide(at), 0.14 + wide(at)],
            false => helped(at, part, strikes),
        };
        let found = found(&loses);
        assert_eq!(found.judged(), Judged::Failed, "{lost:?}");
    }
}

#[test]
fn a_miss_that_is_nearer_nothing_by_luck_is_not_enough() {
    let by_luck = |at: usize, part: Part, strikes: Strikes| match (part, strikes) {
        (Part::Day, FURTHER_OUT) => {
            let gained = if at.is_multiple_of(4) { 0.13 } else { -0.03 };
            [0.105 + wide(at), 0.105 + wide(at) - gained]
        }
        _ => helped(at, part, strikes),
    };
    let found = found(&by_luck);
    let day = found.parts.last().unwrap();
    assert!(day.with.over_many_days.is_trusted(), "{day:?}");
    assert!(!day.without.over_many_days.is_trusted());
    let nearer = day.nearer_in.unwrap();
    assert!(0.5 < nearer && nearer < NEARER_IN, "{nearer}");
    assert_eq!(found.judged(), Judged::Failed);
}

#[test]
fn the_further_out_parts_together_must_come_nearer_too() {
    let apart = |at: usize, part: Part, strikes: Strikes| match (part, strikes) {
        (Part::Midday | Part::Afternoon, FURTHER_OUT) => [0.12 + wide(at), -0.5 + wide(at)],
        _ => helped(at, part, strikes),
    };
    let found = found(&apart);
    let ([without, with], nearer) = found.together;
    assert!((without.unwrap() - 0.125).abs() < 1e-9);
    assert!((with.unwrap() + 0.235).abs() < 1e-9);
    assert_eq!(nearer, Some(0.0));
    assert_eq!(found.judged(), Judged::Failed);
}

#[test]
fn without_a_day_read_with_the_usual_smile_nothing_is_said() {
    let mut days = days(&helped);
    for day in &mut days {
        day.bent.clear();
        day.on_the_same.clear();
    }
    assert_eq!(in_time(&days, 50).judged(), Judged::NotRead);
    assert_eq!(in_time(&[], 50).judged(), Judged::NotRead);
}

#[test]
fn the_report_names_the_rule_each_year_the_answer_and_the_other_half_of_the_question() {
    let told = in_time_json(&found(&helped));
    assert_eq!(told["answer"], "passed");
    assert_eq!((&told["rule"], &told["looks"]), (&json!("m"), &json!(3)));
    assert!(
        told["about"]
            .as_str()
            .unwrap()
            .contains("beside_the_rule_named")
    );
    let morning = &told["parts"][1];
    assert_eq!(morning["part"], "09:30_to_11:20");
    assert_eq!(morning["strikes"], "further_out");
    assert_eq!(
        (&morning["years"][0]["year"], &morning["years"][0]["days"]),
        (&json!(2023), &json!(40))
    );
    assert_eq!(morning["over_many_days"]["without"]["outcome"], "failed");
    assert_eq!(morning["over_many_days"]["with"]["outcome"], "trusted");
}

#[test]
fn in_a_market_that_bends_its_own_gain_takes_the_miss_away_and_the_other_way_adds_to_it() {
    let read = judged(Market {
        wings_still_from: 4.0,
        ..market(0.5, 0.0)
    });
    let of = |times: f64| -> InTime {
        let grows = grows_as(&read, times);
        let bent = |day: &crate::whatif::judge::Judged| {
            decay_of(day, |_, _| None, Some(grows[day.day.days_left]))
        };
        let days = read.iter().map(bent);
        in_time(&days.collect::<Vec<DecayOfDay>>(), 50)
    };
    let (right, wrong) = (of(1.0), of(-1.0));
    let ([without, with], _) = right.together;
    let (without, with) = (without.unwrap(), with.unwrap());
    let further = wrong.together.0[1].unwrap();
    assert!(with.abs() < 0.3 * without.abs(), "{with} for {without}");
    assert!(
        further.abs() > 1.2 * without.abs(),
        "{further} for {without}"
    );
    assert_eq!(
        wrong.together.0[0],
        Some(without),
        "the same days and options"
    );
}

#[test]
fn both_tries_hold_the_same_options_and_without_a_usual_smile_there_is_no_second() {
    let held = judged(market(0.5, 0.0));
    let grows = grows_as(&held, 1.0);
    let whole = decay_of(&held[1], |_, _| None, Some(grows[0]));
    assert!(!whole.bent.is_empty());
    assert_eq!(whole.on_the_same.len(), whole.bent.len());
    for (place, sums) in &whole.on_the_same {
        assert_eq!(sums.options, whole.bent[place].options, "{place:?}");
        assert_eq!(sums.clock, whole.bent[place].clock, "{place:?}");
    }
    let without = decay_of(&held[1], |_, _| None, None);
    assert!(without.on_the_same.is_empty() && without.bent.is_empty());
    assert_eq!(without.parts, whole.parts);
    assert!(whole.bent.keys().all(|(part, _)| part.is_by_day()));
}
