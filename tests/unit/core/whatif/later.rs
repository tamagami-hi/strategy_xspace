use super::*;
use crate::whatif::errors::{Row, day_errors};
use crate::whatif::form::{Form, Kind};
use crate::whatif::growth::PLACES;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::make::YearRule;
use crate::whatif::make::tests::known_rules;
use crate::whatif::measure::tests::{Whole, setting, whole_of};
use crate::whatif::measure::{Measured, made_from};
use crate::whatif::numbers::Learns;
use crate::whatif::rule::ChosenRule;
use crate::whatif::rule::tests::chosen_with;
use std::sync::OnceLock;
use time::macros::date;

pub(crate) const A_WEEK: usize = 5;
pub(crate) const FORM: Form = Form {
    shape: Shape::Height,
    kind: Kind::One,
};
pub(crate) const EVERY: u64 = 3_600;

pub(crate) fn market() -> Market {
    let years = [
        date!(2019 - 09 - 02),
        date!(2020 - 03 - 02),
        date!(2021 - 03 - 01),
    ];
    let dates = years.into_iter().flat_map(|from| weekdays(from, 30));
    let truth = Truth::Height {
        fall: 1.4,
        rise: 0.8,
    };
    Market {
        days_an_expiry: A_WEEK,
        tilt_swing: 0.6,
        ..Market::of(truth, dates.collect())
    }
}

pub(crate) fn rule_of(years: &[YearRule]) -> ChosenRule {
    let mut rule = chosen_with(ChosenRule::dials_of(FORM, years));
    rule.form = FORM;
    rule
}

pub(crate) fn week() -> &'static (Whole, Measured) {
    static WEEK: OnceLock<(Whole, Measured)> = OnceLock::new();
    WEEK.get_or_init(|| {
        let whole = whole_of(market());
        let measured = whole.measured(&setting(4));
        (whole, measured)
    })
}

pub(crate) fn judged(held: &Held, days_left: usize) -> Judged {
    let days = held.market.days();
    let day = days.iter().rfind(|day| day.days_left == days_left).unwrap();
    Judged::read(*day, &held.market.frames(day), &held.known()).unwrap()
}

#[test]
fn a_day_lies_in_the_group_of_its_days_left_and_the_last_two_in_none() {
    let held: Vec<_> = (0..7)
        .map(|left| Later::of(left).map(Later::name))
        .collect();
    let more = Some("4_or_more");
    assert_eq!(held, [None, None, Some("2"), Some("3"), more, more, more]);
}

#[test]
fn a_day_is_priced_by_the_shared_numbers_and_by_its_group_s_own_on_the_same_options() {
    let (Whole { held, .. }, measured) = week();
    let made = &measured.kept.years;
    let day = judged(held, 2);
    let rule = rule_of(made);
    let shared = rule.for_year(2021).unwrap();
    let other = known_rules().iter().find(|rule| rule.year == 2021).unwrap();
    assert!(Key::all().any(|key| other.at(FORM, key).is_some()));
    let own = Ruled {
        form: FORM,
        rule: other,
    };
    let priced = |its_own, lines| {
        let numbers = Numbers {
            shared,
            its_own,
            lines,
        };
        later_day(&day, EVERY, numbers)
    };
    let found = priced(Some(own), [None, None]);
    let expected = day_errors(&day, EVERY, &[&shared, &own, &own, &own]);
    assert_eq!(
        found.errors, expected,
        "without a line its own numbers stand"
    );
    let expected = day_errors(&day, EVERY, &[&shared, &shared, &own, &own]);
    assert_eq!(priced(None, [Some(own), None]).errors, expected);
    let expected = day_errors(&day, EVERY, &[&shared, &shared, &shared, &own]);
    assert_eq!(priced(None, [None, Some(own)]).errors, expected);
    let without = |its_own| priced(its_own, [None, None]);
    let alone = without(None);
    for row in &alone.errors.rows {
        assert_eq!(row.errors[SHARED], row.errors[EACH_ITS_OWN]);
    }
    let empty = YearRule::clone(&known_rules()[0]);
    assert!(empty.is_empty());
    let nothing = Ruled {
        form: FORM,
        rule: &empty,
    };
    assert_eq!(without(Some(nothing)), alone, "a missing number is shared");
    assert_ne!(found.errors, alone.errors);
}

#[test]
fn the_cells_hold_every_judged_option_once_with_its_misses_and_its_time_value() {
    let (Whole { held, .. }, measured) = week();
    let made = &measured.kept.years;
    let day = judged(held, 3);
    let rule = rule_of(made);
    let shared = rule.for_year(2021).unwrap();
    let numbers = Numbers {
        shared,
        its_own: None,
        lines: [None, None],
    };
    let found = later_day(&day, EVERY, numbers);
    let mut cells: BTreeMap<_, Sums> = BTreeMap::new();
    for (place, sums) in &found.cells {
        assert!(place.distance != Distance::Beyond && sums.options > 0);
        assert!(sums.time_value > 0.0, "{place:?} {sums:?}");
        let of = (place.after, place.way, place.distance, place.hour);
        cells.entry(of).or_default().add(sums);
        for rule in 0..TOLD {
            assert!(sums.signed[rule].abs() <= sums.missed[rule] + 1e-9);
        }
    }
    let rows = found.errors.rows.iter().filter(|row| row.is_judged());
    let rows: Vec<&Row> = rows.collect();
    assert_eq!(rows.len(), cells.len());
    for row in rows {
        let sums = cells[&(row.key.after, row.key.way, row.distance, row.hour)];
        assert_eq!(sums.options, row.options);
        for (missed, error) in sums.missed.iter().zip(&row.errors) {
            assert!((missed - error).abs() < 1e-6);
        }
    }
    let signed = |rule: usize| {
        let each = found.cells.values().map(|sums| sums.signed[rule]);
        (
            each.clone().any(|off| off < 0.0),
            each.clone().any(|off| off > 0.0),
        )
    };
    assert_eq!(
        signed(0),
        (true, true),
        "too cheap in one cell, too dear in another"
    );
    let puts = found.cells.keys().filter(|place| place.is_a_put).count();
    assert!(puts > 0 && puts < found.cells.len());
}

#[test]
fn own_numbers_are_made_from_the_days_given_alone_by_the_rule_s_own_steps() {
    let (whole, measured) = week();
    let every: Vec<_> = whole.days.iter().collect();
    let made = made_from(&every, &setting(4), |day| whole.read(day));
    assert_eq!(made, measured.kept.years);
    let two = whole.days.iter().filter(|day| day.day().days_left == 2);
    let own = made_from(&two.collect::<Vec<_>>(), &setting(4), |day| whole.read(day));
    let last = own.iter().find(|rule| rule.year == 2021).unwrap();
    for key in Key::all() {
        let made = last.at(FORM, key);
        assert!(made.is_none_or(|made| made.days <= 12), "{key:?}");
        if key.group != crate::whatif::form::Group::More {
            assert!(made.is_none_or(|made| made.from != key.group));
        }
    }
}

#[test]
fn numbers_may_be_taught_by_the_other_years_or_by_every_year_and_their_own() {
    let (whole, _) = week();
    let every: Vec<_> = whole.days.iter().collect();
    let taught = |learns: Learns| {
        let mut setting = setting(4);
        (setting.numbers.learns, setting.numbers.drifts) = (learns, 2);
        made_from(&every, &setting, |day| whole.read(day))
    };
    let of = |rule: &YearRule| -> Vec<_> {
        let made = Key::all().map(|key| rule.at(FORM, key));
        made.map(|made| made.map(|made| (made.time.step, made.dial, made.days)))
            .collect()
    };
    let plain = taught(Learns::FromTheYearsBefore);
    let before = |year: i32| of(plain.iter().find(|rule| rule.year == year).unwrap());
    assert_eq!(plain.len(), 3);
    let others = taught(Learns::FromTheOtherYears);
    let years = |made: &[YearRule]| made.iter().map(|rule| rule.year).collect::<Vec<i32>>();
    assert_eq!(
        years(&others),
        [2020, 2021],
        "2019 is not judged and teaches"
    );
    assert_eq!(of(&others[1]), before(2021), "nothing lies after the last");
    assert_ne!(of(&others[0]), before(2020), "2021 teaches 2020 too");
    let own = taught(Learns::FromEveryYear);
    assert_eq!(years(&own), [2020, 2021]);
    for rule in &own {
        assert_eq!(of(rule), before(2022), "{}", rule.year);
    }
}

#[test]
fn a_night_s_bend_is_read_from_the_evening_to_the_next_morning_of_the_same_expiry() {
    let (Whole { held, .. }, _) = week();
    let days = held.market.days();
    let at = days.iter().position(|day| day.days_left == 3).unwrap();
    let read = |at: usize| {
        let day = &days[at];
        let judged = Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
        bending(&judged, EVERY)
    };
    let (evening, morning) = (read(at), read(at + 1));
    assert_eq!((evening.days_left, morning.days_left), (3, 2));
    assert!(
        (0..PLACES.len())
            .filter(|place| evening.by_day.reaches(*place))
            .count()
            >= 4
    );
    let of = |evening: &Bending, morning: &Bending| {
        over_the_night(
            evening.evening.as_ref().unwrap(),
            morning.morning.as_ref().unwrap(),
        )
    };
    let night = of(&evening, &morning).unwrap();
    assert!(night.gone > 0.0 && night.gone < 1.0, "{}", night.gone);
    let [then, now] = night.bends.unwrap();
    assert!(
        then > 0.0 && now > 0.0 && (then / now - 1.0).abs() < 0.5,
        "{then} {now}"
    );
}
