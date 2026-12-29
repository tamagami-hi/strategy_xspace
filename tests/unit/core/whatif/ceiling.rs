use super::*;
use crate::whatif::later::tests::{EVERY, judged, rule_of, week};
use crate::whatif::measure::tests::Whole;
use crate::whatif::walk::tests::Bell;

const YEARS: [i32; 3] = [2021, 2022, 2023];
const PLAIN: (Shifted, Taught) = (Shifted::Not, Taught::ByTheirOwn);

pub(crate) fn made_days(
    (count, days_left): (usize, usize),
    mut off: impl FnMut((usize, usize), &Cell, i32) -> f64,
) -> Vec<CeilingDay> {
    let mut each = Vec::new();
    for at in 0..count {
        let year = YEARS[at % YEARS.len()];
        let date = Date::from_ordinal_date(year, 1 + (at / YEARS.len()) as u16).unwrap();
        let mut cells = BTreeMap::new();
        for after in LENGTHS {
            for way in Way::ALL {
                for hour in [Hour::Morning, Hour::Noon] {
                    let cell = Cell {
                        after,
                        way,
                        is_a_put: true,
                        distance: Distance::Near,
                        hour: Some(hour),
                    };
                    let curves = |rule: usize| {
                        let off = off((at, rule), &cell, year);
                        std::array::from_fn(|at| ((off + shift(at)).abs() / 4.0) as f32)
                    };
                    cells.insert(cell, Box::new(std::array::from_fn(curves)));
                }
            }
        }
        each.push(CeilingDay {
            date,
            days_left,
            cells,
        });
    }
    each
}

fn gained(days: &[CeilingDay], rule: usize, how: (Shifted, Taught)) -> Less {
    let days: Vec<&CeilingDay> = days.iter().collect();
    let dates: Vec<Date> = days.iter().map(|day| day.date).collect();
    less(
        &dates,
        &misses(&days, SHARED, PLAIN),
        &misses(&days, rule, how),
    )
}

const HOWS: [(Shifted, Taught); 4] = [
    (Shifted::ByCell, Taught::ByTheOtherYears),
    (Shifted::ByCell, Taught::ByTheirOwn),
    (Shifted::ByCellAndHour, Taught::ByTheOtherYears),
    (Shifted::ByCellAndHour, Taught::ByTheirOwn),
];

#[test]
fn a_lean_that_every_year_has_is_taken_away_by_the_other_years_as_well() {
    let mut bell = Bell::new(3);
    let days = made_days((900, 2), |_, _, _| 0.02 + 0.03 * bell.drawn());
    for how in HOWS {
        let less = gained(&days, SHARED, how);
        for gain in less.each.into_iter().chain([less.together]) {
            assert!((gain - 0.178).abs() < 0.03, "{how:?} {less:?}");
        }
        let [low, high] = less.range.unwrap();
        assert!(0.1 < low && low < less.together && less.together < high);
        assert_eq!(less.in_redraws, 1.0);
    }
    let every: Vec<&CeilingDay> = days.iter().collect();
    let found = leanings(&every, SHARED);
    assert_eq!(found.len(), LENGTHS.len() * Way::ALL.len());
    for leaning in found {
        assert_eq!((leaning.days, leaning.is_inside), (900, true));
        assert!((leaning.shift + 0.02).abs() < 0.0051, "{leaning:?}");
    }
}

#[test]
fn luck_alone_gains_on_the_days_themselves_and_nothing_by_the_other_years() {
    let mut bell = Bell::new(5);
    let days = made_days((150, 2), |_, _, _| 0.03 * bell.drawn());
    let of = |taught| gained(&days, SHARED, (Shifted::ByCellAndHour, taught));
    let (own, others) = (of(Taught::ByTheirOwn), of(Taught::ByTheOtherYears));
    assert!(own.each.iter().all(|gain| *gain >= 0.0), "{own:?}");
    assert!(own.together > 0.001, "{own:?}");
    assert!(others.together < 0.0, "{others:?}");
    assert!(others.range.unwrap()[0] < 0.0 && others.in_redraws < 0.1);
}

#[test]
fn a_lean_of_one_year_alone_is_not_known_to_the_others() {
    let mut bell = Bell::new(7);
    let days = made_days((900, 2), |_, _, year| match year {
        2022 => 0.06 + 0.02 * bell.drawn(),
        _ => 0.02 * bell.drawn(),
    });
    let others = gained(&days, SHARED, HOWS[0]);
    let own = gained(&days, SHARED, HOWS[1]);
    assert!(others.together < own.together, "{others:?} {own:?}");
    assert!(others.together < 0.0 && own.together > 0.0);
}

#[test]
fn a_lean_of_the_mornings_alone_is_taken_whole_only_by_the_hour() {
    let mut bell = Bell::new(9);
    let days = made_days((900, 2), |_, cell, _| {
        let lean = f64::from(u8::from(cell.hour == Some(Hour::Morning)));
        0.05 * lean + 0.01 * bell.drawn()
    });
    let [by_cell, _, by_hour, _] = HOWS.map(|how| gained(&days, SHARED, how).together);
    assert!(
        by_hour > 0.6 && by_hour > by_cell + 0.2,
        "{by_hour} {by_cell}"
    );
}

#[test]
fn fewer_than_forty_days_teach_nothing_and_other_numbers_are_held_against_the_shared() {
    let lean = |rule: usize| if rule == 1 { 0.01 } else { 0.04 };
    let few = made_days((39, 2), |(_, rule), _, _| lean(rule));
    assert_eq!(gained(&few, SHARED, HOWS[1]).together, 0.0);
    let enough = made_days((40, 2), |(_, rule), _, _| lean(rule));
    assert!((gained(&enough, SHARED, HOWS[1]).together - 1.0).abs() < 1e-6);
    assert_eq!(gained(&enough, SHARED, HOWS[0]).together, 0.0);
    let refit = gained(&enough, 1, PLAIN);
    assert!((refit.together - 0.75).abs() < 1e-6, "{refit:?}");
}

#[test]
fn a_day_s_misses_are_those_of_its_errors_and_a_shift_is_a_share_of_the_rule_s_time_value() {
    let (Whole { held, .. }, measured) = week();
    let day = judged(held, 3);
    let rule = rule_of(&measured.kept.years);
    let shared = rule.for_year(2021).unwrap();
    let dialled: [&dyn Dialled; RULES] = [&shared; RULES];
    let found = ceiling_day(&day, EVERY, &dialled);
    let errors = crate::whatif::errors::day_errors(&day, EVERY, &[&shared]);
    let [missed] = misses(&[&found], SHARED, PLAIN)[..] else {
        panic!("one day")
    };
    for (after, missed) in LENGTHS.into_iter().zip(missed) {
        let means = errors.means(|row| row.is_judged() && row.key.after == after);
        assert!((missed - means.unwrap()[SIMPLE]).abs() < 1e-4, "{after:?}");
    }
    let mut last = [[0.0; 2]; LENGTHS.len()];
    let (mut worth, mut options) = ([0.0; LENGTHS.len()], [0.0; LENGTHS.len()]);
    let seen = |pair: &Pair<'_>, contract: &Contract, prices: &[f64]| {
        let Some(at) = LENGTHS.iter().position(|after| *after == pair.key.after) else {
            return;
        };
        let above = pair.ahead.strike_at(0.0) - contract.strike;
        let way = if contract.side == Side::Put {
            -above
        } else {
            above
        };
        let time_value = prices[SIMPLE] - way.max(0.0);
        for (sum, by) in last[at].iter_mut().zip([-0.15, 0.15]) {
            *sum += (prices[SIMPLE] + by * time_value - contract.real).abs();
        }
        worth[at] += time_value;
        options[at] += 1.0;
    };
    errors_seen(&day, day.starts(EVERY), &[&shared], seen);
    for (at, after) in LENGTHS.into_iter().enumerate() {
        assert!(worth[at] > 0.0);
        for (end, expected) in [0, SHIFTS - 1].into_iter().zip(last[at]) {
            let cells = found.cells.iter().filter(|(cell, _)| cell.after == after);
            let sum: f64 = cells.map(|(_, held)| f64::from(held[SHARED][end])).sum();
            assert!((sum - expected / options[at]).abs() < 1e-3, "{after:?}");
        }
    }
}
