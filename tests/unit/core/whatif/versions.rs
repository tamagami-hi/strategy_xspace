use super::*;
use crate::whatif::errors::{Distance, Fast, Hour, Priced, Row};
use crate::whatif::form::{After, Group, Way};
use crate::whatif::judge::Missed;
use time::Date;
use time::macros::date;

const COLUMNS: usize = SIMPLE + Memory::TRIED.len() * (Form::COUNT + 1);

fn form(name: &str) -> Form {
    Form::all().find(|form| form.name() == name).unwrap()
}

fn day(date: Date, group: Group, errors: &dyn Fn(usize) -> f64) -> DayErrors {
    let errors: Vec<f64> = (0..COLUMNS).map(errors).collect();
    let key = |after| Key {
        after,
        group,
        way: Way::Fall,
    };
    let row = |after| Row {
        key: key(after),
        hour: Hour::Morning,
        distance: Distance::Near,
        settled: false,
        options: 1,
        errors: errors.clone(),
    };
    DayErrors {
        date,
        days_left: usize::from(group != Group::ExpiryDay),
        vix: 12.0,
        largest: [0.0; 2],
        gaps: [None; 2],
        rows: vec![row(After::Sixty)],
        fast: vec![Fast {
            way: Way::Fall,
            after: After::Sixty,
            start: 0,
            settled: false,
            options: 1,
            errors: errors.clone(),
            settles_at: 100.0,
            near: Priced {
                options: 1,
                real: 1.0,
                time_value: 1.0,
                predicted: errors.clone(),
            },
            far_puts: Priced::default(),
            far_calls: Priced::default(),
        }],
        missed: Missed::new(),
    }
}

fn year_of(year: i32, count: usize, errors: &dyn Fn(usize) -> f64) -> Vec<DayErrors> {
    let first = Date::from_ordinal_date(year, 1).unwrap();
    let dates = std::iter::successors(Some(first), |date| date.next_day());
    dates
        .take(count)
        .map(|date| day(date, Group::OneLeft, errors))
        .collect()
}

fn best_at(best: Memory) -> impl Fn(usize) -> f64 {
    move |column| match column {
        0 | 1 => 9.0,
        _ if column >= COLUMNS - Memory::TRIED.len() => 0.0,
        _ => match Memory::TRIED[(column - SIMPLE) / Form::COUNT] == best {
            true => 1.0,
            false => 2.0,
        },
    }
}

#[test]
fn a_year_takes_the_memory_with_the_least_errors_of_the_years_before_it_alone() {
    let mut days = year_of(2020, 30, &best_at(Memory::Halving(60)));
    days.extend(year_of(2021, 40, &best_at(Memory::Halving(500))));
    let found = memories(&days, &[2020, 2021, 2022], 30);
    let of = |year| memory_of(&found, year, form("b_grows"));
    assert_eq!(of(2020), Memory::AllAlike, "nothing is scored before it");
    assert_eq!(of(2021), Memory::Halving(60));
    assert_eq!(of(2022), Memory::Halving(500));
    assert_eq!(of(2030), Memory::AllAlike, "a year without a choice");
    let scored = |year| found.iter().find(|held| held.year == year).unwrap();
    let scored = [2020, 2021, 2022].map(|year| scored(year).days_scored);
    assert_eq!(scored, [0, 30, 70]);
    let without_the_last = memories(&days[..30], &[2020, 2021], 30);
    assert_eq!(
        found[..18],
        without_the_last[..],
        "a later day changes nothing"
    );
    let too_few = memories(&days, &[2021, 2022], 31);
    assert_eq!(memory_of(&too_few, 2021, form("c_one")), Memory::AllAlike);
    assert_eq!(
        memory_of(&too_few, 2022, form("c_one")),
        Memory::Halving(500)
    );
}

#[test]
fn each_form_has_a_memory_of_its_own_and_of_equals_the_longer_is_taken() {
    let (blend, slope) = (form("a_one"), form("c_one"));
    let errors = |column: usize| {
        let of = |memory: usize, form| column == by_the_year(memory, form);
        match () {
            () if of(3, blend) || of(4, blend) => 1.0,
            () if of(5, slope) => 1.0,
            () => 2.0,
        }
    };
    let found = memories(&year_of(2020, 5, &errors), &[2021], 5);
    assert_eq!(memory_of(&found, 2021, blend), Memory::Halving(250));
    assert_eq!(memory_of(&found, 2021, slope), Memory::Halving(60));
    assert_eq!(memory_of(&found, 2021, form("b_one")), Memory::AllAlike);
}

#[test]
fn a_day_further_from_the_expiry_scores_no_memory() {
    let further = |date| day(date, Group::More, &best_at(Memory::Halving(60)));
    let mut days = year_of(2020, 4, &best_at(Memory::Halving(500)));
    days.extend((1..9).map(|at| further(date!(2020 - 02 - 01).replace_day(at).unwrap())));
    let found = memories(&days, &[2021], 1);
    assert_eq!(found[0].days_scored, 4);
    assert_eq!(found[0].memory, Memory::Halving(500));
}

#[test]
fn the_remembering_version_reads_every_form_by_its_year_s_memory_and_the_simple_rules_as_they_are()
{
    let numbered = |column: usize| column as f64;
    let mut days = year_of(2020, 2, &numbered);
    days.extend(year_of(2021, 1, &numbered));
    let mut alike = days.clone();
    alike[0].missed.insert("named".to_string(), 7);
    let slope = form("c_one");
    let chosen = [FormsMemory {
        year: 2021,
        form: slope,
        memory: Memory::Halving(125),
        days_scored: 2,
        sums: Vec::new(),
    }];
    let found = remembered(&days, &alike, &chosen);
    let plain: Vec<f64> = (0..SIMPLE + Form::COUNT).map(numbered).collect();
    assert_eq!(found[0].rows[0].errors, plain);
    assert_eq!(found[0].missed, alike[0].missed);
    let mut own = plain;
    own[SIMPLE + slope.at()] = by_the_year(4, slope) as f64;
    assert_eq!(found[2].rows[0].errors, own);
    assert_eq!(found[2].fast[0].errors, own);
    assert_eq!(found[2].fast[0].near.predicted, own);
    assert_eq!(found[2].fast[0].far_puts, Priced::default());
}

fn version(dials: DialsOf, errors: &dyn Fn(i32, usize) -> f64) -> Version {
    let numbers = Numbers {
        redraws: 200,
        ..Numbers::plan()
    };
    let years = [2020, 2021].map(|year| year_of(year, 10, &|column| errors(year, column)));
    let days: Vec<DayErrors> = years.concat();
    let days = days
        .iter()
        .map(|day| day.of_rules(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]));
    Version::of((dials, numbers), Vec::new(), days.collect(), (None, None))
}

#[test]
fn what_the_memory_gains_is_told_over_all_days_and_for_each_year_between_the_two_chosen_forms() {
    let (blend, slope) = (form("a_one"), form("c_one"));
    let alike = version(DialsOf::EveryDayAlike, &|_, column| {
        if column == SIMPLE + blend.at() {
            1.0
        } else {
            3.0
        }
    });
    let by_memory = version(DialsOf::EachYearsMemory, &|year, column| {
        let slope = column == SIMPLE + slope.at();
        match (slope, year) {
            (true, 2020) => 1.5,
            (true, _) => 0.25,
            _ => 3.0,
        }
    });
    let found = gained(&alike, &by_memory);
    let told: Vec<_> = found
        .iter()
        .map(|held| (held.year, held.days, held.alike, held.remembered))
        .collect();
    assert_eq!(
        told,
        [
            (None, 20, 20.0, 17.5),
            (Some(2020), 10, 10.0, 15.0),
            (Some(2021), 10, 10.0, 2.5),
        ]
    );
    let better: Vec<f64> = found
        .iter()
        .filter_map(|held| held.better_in_redraws)
        .collect();
    assert!(better[0] > 0.5 && better[0] < 1.0, "{better:?}");
    assert_eq!(better[1..], [0.0, 1.0]);
}

#[test]
fn the_shown_rows_hold_one_dial_by_the_year_and_by_the_month_and_each_day_counts_once() {
    let mut days = year_of(2020, 1, &|column| column as f64);
    days.extend(year_of(2020, 1, &|column| 3.0 * column as f64));
    days[1].rows[0].options = 5;
    let mut beyond = days[0].rows[0].clone();
    beyond.distance = Distance::Beyond;
    days[0].rows.push(beyond);
    days[1].rows[0]
        .errors
        .iter_mut()
        .for_each(|error| *error *= 5.0);
    let found = shown(&days);
    assert_eq!(found.len(), 1);
    let row = &found[0];
    assert_eq!((row.year, row.days), (2020, 2));
    assert_eq!(row.key, days[0].rows[0].key);
    assert_eq!(row.simple, [0.0, 2.0]);
    let twice = |column: usize| 2.0 * column as f64;
    for memory in 0..Memory::TRIED.len() {
        assert_eq!(row.by_the_year[memory], twice(by_the_year(memory, SHOWN)));
        assert_eq!(row.by_the_month[memory], twice(COLUMNS - 6 + memory));
    }
}
