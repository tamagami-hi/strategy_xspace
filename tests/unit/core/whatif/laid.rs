use super::*;
use crate::whatif::bends::tests::{grows_as, judged, market};
use crate::whatif::bends_beside::Out;
use crate::whatif::bends_beside::tests as single;
use crate::whatif::bends_in_time::tests::{Of, days, helped};
use crate::whatif::form::{Dial, Form, Key, Kind, Shape};
use crate::whatif::growth::tests::growth;
use crate::whatif::made::Market;
use crate::whatif::rule::tests::chosen;
use crate::whatif::rule::{KeyDial, YearDials};

pub(crate) const REDRAWS: usize = 100;

fn dials(answer: f64, bend: Option<Growth>) -> Vec<KeyDial> {
    let dial = |key: Key| KeyDial {
        key,
        time: 0.0,
        time_range: None,
        drift: 0.0,
        drift_range: None,
        drift_inside: true,
        bend: bend.filter(|_| key.group.days_left().is_some()),
        dial: Dial::One { dial: answer },
        ranges: Vec::new(),
        days: 40,
        from: key.group,
        inside: true,
    };
    Key::all().map(dial).collect()
}

fn of_years(years: &[(i32, f64, Option<Growth>)]) -> ChosenRule {
    let of = |(year, answer, bend): &(i32, f64, Option<Growth>)| YearDials {
        year: *year,
        dials: dials(*answer, *bend),
    };
    let bends = years.iter().any(|(_, _, bend)| bend.is_some());
    ChosenRule {
        form: Form {
            shape: Shape::Height,
            kind: Kind::One,
        },
        bends_sha256: bends.then(|| "be".to_string()),
        years: years.iter().map(of).collect(),
        ..chosen()
    }
}

pub(crate) fn no_errors(day: &Day) -> DayErrors {
    DayErrors {
        date: day.date,
        days_left: day.days_left,
        vix: 13.0,
        largest: [0.0; 2],
        gaps: [None; 2],
        rows: Vec::new(),
        fast: Vec::new(),
        missed: Default::default(),
    }
}

pub(crate) fn laid_days(of: Of<'_>, further: [f64; 2]) -> Vec<LaidDay> {
    let each = days(of).into_iter().enumerate();
    let each = each.map(|(at, in_time)| {
        let left = in_time.days_left;
        let expiry = in_time.date + time::Duration::days(left as i64);
        let day = Day {
            date: in_time.date,
            expiry,
            days_left: left,
        };
        LaidDay {
            day,
            nifty_expires: None,
            beside: DayBeside {
                date: in_time.date,
                ..single::day(at, [1.0, 1.0], further)
            },
            errors: no_errors(&day),
            parts: DayParts::new(),
            in_time,
        }
    });
    each.collect()
}

#[test]
fn finnifty_judges_from_19_october_2022_to_the_end_of_2023_and_banknifty_where_the_study_counted() {
    let when = |on: LaidOn, dates: [Date; 4]| dates.map(|date| on.when(date));
    let expected = [When::Before, When::Judging, When::Judging, When::After];
    let of_finnifty = [
        date!(2022 - 10 - 18),
        date!(2022 - 10 - 19),
        date!(2023 - 12 - 31),
        date!(2024 - 01 - 01),
    ];
    assert_eq!(when(LaidOn::Finnifty, of_finnifty), expected);
    let of_banknifty = [
        date!(2019 - 01 - 17),
        date!(2019 - 01 - 18),
        date!(2023 - 12 - 31),
        date!(2025 - 01 - 01),
    ];
    assert_eq!(when(LaidOn::Banknifty, of_banknifty), expected);
    for on in LaidOn::ALL {
        assert_eq!(LaidOn::from_name(on.index().name()), Some(on));
        assert_eq!(on.index().clock_index(), on.index());
    }
    assert_eq!(LaidOn::from_name("NIFTY"), None);
    assert_eq!(LaidOn::from_name("SENSEX"), None);
}

#[test]
fn banknifty_can_only_stop_the_rule_and_finnifty_judges_it() {
    let every = [Answer::Passed, Answer::Failed, Answer::NotRead];
    let says = |on: LaidOn| every.map(|answer| on.says(answer));
    let banknifty = ["not_stopped", "stopped", "not_read"];
    assert_eq!(says(LaidOn::Banknifty), banknifty);
    assert_eq!(says(LaidOn::Finnifty), ["passed", "failed", "not_read"]);
}

#[test]
fn both_rules_give_a_day_the_numbers_of_the_years_before_its_own_and_no_later_ones() {
    let day = &judged(market(0.5, 0.0))[1];
    assert_eq!(day.day.date.year(), 2023);
    let laid = |own: (f64, f64), others: (f64, f64)| {
        let years = |answer: f64, other: f64, bend: Option<f64>| {
            of_years(&[
                (2022, other, bend.map(|_| growth(other))),
                (2023, answer, bend.map(growth)),
                (2024, -other, bend.map(|_| growth(-other))),
            ])
        };
        let today = years(own.0, others.0, None);
        let new = years(own.1, others.1, Some(own.1));
        let rules = Rules::of(&today, &new).unwrap();
        rules.laid(day, None, 900).unwrap()
    };
    let found = laid((1.0, 0.5), (3.0, 4.0));
    assert_eq!(found, laid((1.0, 0.5), (0.2, 7.0)), "no other year enters");
    let other_today = laid((1.2, 0.5), (3.0, 4.0));
    assert_ne!(found.errors, other_today.errors);
    assert_ne!(found.beside, other_today.beside);
    assert_eq!(found.in_time, other_today.in_time, "the clock alone");
    let other_new = laid((1.0, 0.7), (3.0, 4.0));
    assert_ne!(found.errors, other_new.errors);
    assert_ne!(found.in_time.bent, other_new.in_time.bent);
    assert_eq!(found.in_time.on_the_same, other_new.in_time.on_the_same);
}

#[test]
fn a_day_without_numbers_from_the_years_before_it_is_left_out_by_name() {
    let day = &judged(market(0.5, 0.0))[1];
    let of = |years: [i32; 2]| {
        let today = of_years(&[(years[0], 1.0, None)]);
        let new = of_years(&[(years[0], 1.0, Some(growth(1.0))), (years[1], 1.0, None)]);
        let rules = Rules::of(&today, &new).unwrap();
        rules.laid(day, None, 900).map(|_| ())
    };
    assert_eq!(of([2023, 2022]), Ok(()));
    assert_eq!(of([2024, 2022]), Err(NO_RULE));
    let today = of_years(&[(2023, 1.0, None)]);
    let new = of_years(&[(2022, 1.0, Some(growth(1.0))), (2023, 1.0, None)]);
    let rules = Rules::of(&today, &new).unwrap();
    assert_eq!(rules.laid(day, None, 900), Err(NO_USUAL_SMILE));
}

#[test]
fn two_rules_that_are_not_nifty_s_or_not_of_one_making_are_refused() {
    let today = of_years(&[(2023, 1.0, None)]);
    let new = of_years(&[(2023, 1.0, Some(growth(1.0)))]);
    let refused = |today: &ChosenRule, new: &ChosenRule| Rules::of(today, new).err();
    assert_eq!(refused(&today, &new), None);
    assert_eq!(refused(&new, &today), Some(NotOneMaking::TodayBends));
    assert_eq!(refused(&today, &today), Some(NotOneMaking::NewDoesNotBend));
    let elsewhere = |rule: &ChosenRule| ChosenRule {
        made_on: "BANKNIFTY".to_string(),
        ..rule.clone()
    };
    let named = Some(NotOneMaking::MadeElsewhere("BANKNIFTY".to_string()));
    assert_eq!(refused(&elsewhere(&today), &new), named);
    assert_eq!(refused(&today, &elsewhere(&new)), named);
    let mut other = new.clone();
    other.inputs.files += 1;
    assert_eq!(refused(&today, &other), Some(NotOneMaking::OtherDays));
    let other = ChosenRule {
        form: Form {
            shape: Shape::Slope,
            ..new.form
        },
        ..new.clone()
    };
    assert_eq!(refused(&today, &other), Some(NotOneMaking::OtherForm));
}

#[test]
fn in_a_market_that_bends_the_new_rule_is_the_nearer_one_in_every_table() {
    let days = judged(Market {
        wings_still_from: 4.0,
        ..market(0.5, 0.0)
    });
    let grows = grows_as(&days, 1.0);
    let today = of_years(&[(2023, 1.0, None)]);
    let mut new = of_years(&[(2023, 1.0, Some(grows[0]))]);
    for held in &mut new.years[0].dials {
        held.bend = held.key.group.days_left().map(|left| grows[left]);
    }
    let rules = Rules::of(&today, &new).unwrap();
    let laid = days.iter().map(|day| rules.laid(day, None, 900).unwrap());
    let laid: Vec<LaidDay> = laid.collect();
    let block = Block::of(laid.iter());
    let found = block.read(&Limits::PLAN, REDRAWS);
    let ([without, with], _) = found.in_time.together;
    let (without, with) = (without.unwrap().abs(), with.unwrap().abs());
    assert!(with < 0.5 * without, "{with} {without}");
    assert_eq!(found.in_time.rule, MOVES);
    let mut far = [0.0; 2];
    for (place, missing) in block.beside.iter().flat_map(|day| &day.places) {
        if place.0 == Out::Further {
            far[0] += missing.rupees[0];
            far[1] += missing.rupees[1];
        }
    }
    assert!(far[1] < 0.6 * far[0], "{far:?}");
    let sums = |rule: usize| -> f64 {
        let rows = block.errors.iter().flat_map(|day| &day.rows);
        rows.map(|row| row.errors[rule]).sum()
    };
    assert!(sums(SIMPLE + 1) < sums(SIMPLE));
    let parts = block.parts.iter().flat_map(|day| day.values());
    let off_by = parts.fold([0.0; 2], |all, told| {
        [all[0] + told.off_by[0], all[1] + told.off_by[1]]
    });
    assert!(off_by[1] < 0.6 * off_by[0], "{off_by:?}");
}

#[test]
fn a_mark_that_only_the_new_rule_misses_is_lost_and_one_that_both_miss_decides_nothing() {
    let days = judged(market(0.0, 0.0));
    let still = Growth {
        gain: [0.0; crate::whatif::growth::PLACES.len()],
        ..growth(1.0)
    };
    let found = |today: f64, new: f64| {
        let today = of_years(&[(2023, today, None)]);
        let new = of_years(&[(2023, new, Some(still))]);
        let rules = Rules::of(&today, &new).unwrap();
        let laid = days.iter().map(|day| rules.laid(day, None, 900).unwrap());
        let laid: Vec<LaidDay> = laid.collect();
        Block::of(laid.iter()).read(&Limits::PLAN, REDRAWS)
    };
    let (right, wrong) = (1.0, 4.0);
    let is_met = |marks: &[Mark]| marks.iter().all(|mark| mark.passed);
    let told = found(right, wrong);
    assert!(is_met(&told.today), "{:?}", told.today);
    assert!(!lost(&told.today, &told.new).is_empty());
    assert_eq!(told.conditions.no_mark_lost, Answer::Failed);
    assert_eq!(found(right, right).conditions.no_mark_lost, Answer::Passed);
    let gained = found(wrong, right);
    assert!(!is_met(&gained.today) && is_met(&gained.new));
    assert_eq!(gained.conditions.no_mark_lost, Answer::Passed);
    let both = found(wrong, wrong);
    assert!(!is_met(&both.today) && !is_met(&both.new));
    assert_eq!(both.conditions.no_mark_lost, Answer::Passed);
    let nothing = Block::default().read(&Limits::PLAN, REDRAWS);
    assert_eq!(nothing.conditions.no_mark_lost, Answer::NotRead);
}

#[test]
fn all_three_conditions_are_asked_and_one_that_fails_is_enough() {
    let (passed, failed, not_read) = (Answer::Passed, Answer::Failed, Answer::NotRead);
    let of = |[time_alone, single_predictions, no_mark_lost]: [Answer; 3]| {
        let conditions = Conditions {
            time_alone,
            single_predictions,
            no_mark_lost,
        };
        conditions.answer()
    };
    assert_eq!(of([passed; 3]), passed);
    for at in 0..3 {
        let mut one = [passed; 3];
        one[at] = failed;
        assert_eq!(of(one), failed, "{at}");
        one[at] = not_read;
        assert_eq!(of(one), not_read, "{at}");
        one[(at + 1) % 3] = failed;
        assert_eq!(of(one), failed, "{at}");
    }
}

#[test]
fn the_two_conditions_of_nifty_are_counted_as_on_nifty() {
    let read = |of: Of<'_>, further: [f64; 2]| {
        let days = laid_days(of, further);
        let found = Block::of(days.iter()).read(&Limits::PLAN, REDRAWS);
        (
            found.conditions.time_alone,
            found.conditions.single_predictions,
        )
    };
    let (passed, failed) = (Answer::Passed, Answer::Failed);
    assert_eq!(read(&helped, [1.0, 1.019]), (passed, passed));
    assert_eq!(read(&helped, [1.0, 1.021]), (passed, failed));
    let turned = |at, part, strikes| {
        let [without, with] = helped(at, part, strikes);
        [with, without]
    };
    assert_eq!(read(&turned, [1.0, 0.8]), (failed, passed));
}
