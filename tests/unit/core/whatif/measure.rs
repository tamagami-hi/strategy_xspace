use super::*;
use crate::whatif::bends_read::NO_BENDS;
use crate::whatif::days::{FreeDay, Index, free_days};
use crate::whatif::errors::KEEPS;
use crate::whatif::form::{After, Dial, Form, Group, Key, Kind, Shape, Way};
use crate::whatif::made::{Held, Market, Truth};
use crate::whatif::make::tests::{small, years};
use crate::whatif::own::own_json;
use crate::whatif::rule::FIRST_VERSION;
use crate::whatif::rule::tests::inputs;
use std::sync::OnceLock;

pub(crate) struct Whole {
    pub held: Held,
    pub days: Vec<FreeDay>,
}

pub(crate) fn whole(truth: Truth) -> Whole {
    whole_of(Market {
        tilt_swing: 0.6,
        ..Market::of(truth, years())
    })
}

pub(crate) fn whole_of(market: Market) -> Whole {
    let held = Held::of(market);
    let calendar = crate::whatif::days::tests::calendar(&held.market.dates);
    let expiries = |dates: &[Date]| {
        let known = held.market.days();
        assert_eq!(dates.len(), known.len());
        known.iter().map(|day| (day.date, day.expiry)).collect()
    };
    let days = free_days(Index::Nifty, &calendar, &held.trading, expiries).days;
    Whole { held, days }
}

impl Whole {
    pub(crate) fn measured(&self, setting: &Setting) -> Measured {
        measure(&self.held.trading, &self.days, setting, |day: &FreeDay| {
            self.read(day)
        })
    }

    pub(crate) fn read(&self, day: &FreeDay) -> Read {
        let frames = self.held.market.frames(day.day());
        Judged::read(*day.day(), &frames, &self.held.known())
            .map_err(|reason| reason.name().to_string())
    }
}

pub(crate) const TRUE: Truth = Truth::Height {
    fall: 1.4,
    rise: 0.8,
};

pub(crate) fn setting(threads: usize) -> Setting {
    Setting {
        numbers: Numbers {
            start_every: 3_720,
            times_every: 5_580,
            coarse: vec![0.0, 0.5, 1.0, 1.5, 2.5],
            drifts: 0,
            ..small()
        },
        limits: Limits::PLAN,
        tested_from: TESTED_FROM,
        threads,
        dials: DialsOf::EveryDayAlike,
        bends: NO_BENDS.clone(),
        form: None,
    }
}

pub(crate) fn true_market() -> &'static Measured {
    static MEASURED: OnceLock<Measured> = OnceLock::new();
    MEASURED.get_or_init(|| whole(TRUE).measured(&setting(4)))
}

fn failed(marks: &[Mark]) -> Vec<&'static str> {
    let failing = marks.iter().filter(|mark| !mark.passed);
    failing.map(|mark| mark.name).collect()
}

#[test]
fn seventy_two_made_up_days_give_the_market_s_truth_back_and_pass_every_mark() {
    let measured = true_market();
    assert_eq!(measured.looked.len(), 72);
    let first: Vec<Date> = whole(TRUE).held.market.dates[..24].to_vec();
    let made_only: Vec<Date> = measured.left_out.iter().map(|(date, _)| *date).collect();
    assert_eq!(made_only, first, "2019 makes dials and tests nothing");
    let reasons = measured.left_out.iter().map(|(_, reason)| &**reason);
    assert!(reasons.clone().all(|reason| reason == NO_RULE));
    assert_eq!(measured.untested_years, Vec::<i32>::new());
    let choice = measured.kept.choice.as_ref().unwrap();
    assert_eq!(choice.form.shape, Shape::Height);
    let tested: Vec<i32> = measured.kept.years.iter().map(|rule| rule.year).collect();
    assert_eq!(tested, [2020, 2021, 2022]);
    assert_eq!(measured.kept.errors.len(), 48);
    assert_eq!((measured.own.len(), measured.nights.len()), (72, 36));
    let years = |year: i32| measured.own.iter().filter(move |day| day.rule_year == year);
    assert_eq!((years(2020).count(), years(2021).count()), (48, 24));
    let own = own_json(&measured.own);
    let hour = own.as_array().unwrap().iter();
    let mut hour = hour.filter(|row| row["after"] == "60" && row["group"] == "1");
    let explained = hour.next().unwrap()["explained"].as_f64().unwrap();
    assert!(explained > 0.8, "{explained}");
    let one = Form {
        shape: Shape::Height,
        kind: Kind::One,
    };
    for (way, truth) in [(Way::Fall, 1.4), (Way::Rise, 0.8)] {
        let key = Key {
            after: After::Sixty,
            group: Group::OneLeft,
            way,
        };
        let made = measured.kept.years[2].at(one, key).unwrap();
        let Dial::One { dial } = made.dial else {
            panic!("{made:?}");
        };
        assert!((dial - truth).abs() < 0.21, "{way:?}: {made:?}");
    }
    assert_eq!(failed(&measured.kept.marks), Vec::<&str>::new());
}

struct Found {
    least: [f64; Shape::ALL.len()],
    times: Vec<f64>,
}

fn found_in(market: Market) -> Found {
    let numbers = Numbers {
        times_every: 2_700,
        start_every: 5_580,
        ..setting(4).numbers
    };
    let setting = Setting {
        numbers,
        ..setting(4)
    };
    let measured = whole_of(market).measured(&setting);
    let choice = measured.kept.choice.as_ref().unwrap();
    let least = Shape::ALL.map(|shape| {
        let of = choice
            .tried
            .iter()
            .filter(|tried| tried.form.shape == shape);
        of.map(|tried| tried.total).fold(f64::INFINITY, f64::min)
    });
    let at = |after, group, way| {
        let made = measured.kept.years[2].at(choice.form, Key { after, group, way });
        made.unwrap().time.alone().time
    };
    let times = [Group::ExpiryDay, Group::OneLeft]
        .into_iter()
        .flat_map(|group| Way::ALL.map(|way| at(After::Sixty, group, way)))
        .collect();
    Found { least, times }
}

#[test]
fn a_flat_smile_that_answers_all_the_same_is_held_by_a_slope_of_its_own() {
    let truth = Truth::Slope {
        fall: 2.0,
        rise: 1.2,
    };
    let found = found_in(Market {
        tilt: 0.0,
        ..Market::of(truth, years())
    });
    let [blend, height, slope] = found.least;
    assert!(
        slope < 0.6 * blend && slope < 0.6 * height,
        "{:?}",
        found.least
    );
}

#[test]
fn a_market_half_way_between_the_simple_rules_is_held_by_a_blend_and_its_time_dial() {
    let half = Truth::Blend {
        fall: 0.5,
        rise: 0.5,
    };
    let found = found_in(Market {
        kept: 0.5,
        ..Market::of(half, years())
    });
    let [blend, height, slope] = found.least;
    assert!(
        blend < 0.6 * height && blend < 0.6 * slope,
        "{:?}",
        found.least
    );
    assert!(
        found.times.iter().all(|time| (time - 0.5).abs() < 0.11),
        "{:?}",
        found.times
    );
    assert!(
        found.times.contains(&0.5),
        "the drift is made at every other time dial, the time dial at each"
    );
}

#[test]
fn a_market_whose_volatility_drifts_is_held_with_its_drift_and_missed_without() {
    let market = || Market {
        drift: 0.4,
        ..Market::of(TRUE, years())
    };
    let of = |drifts: i32| {
        let numbers = Numbers {
            drifts,
            ..setting(4).numbers
        };
        let measured = whole_of(market()).measured(&Setting {
            numbers,
            ..setting(4)
        });
        let choice = measured.kept.choice.clone().unwrap();
        let totals = choice.tried.iter().map(|tried| tried.total);
        let least = totals.fold(f64::INFINITY, f64::min);
        let key = |way| Key {
            after: After::Sixty,
            group: Group::OneLeft,
            way,
        };
        let one = Form {
            shape: Shape::Height,
            kind: Kind::One,
        };
        let made = Way::ALL.map(|way| measured.kept.years[2].at(one, key(way)).unwrap().clone());
        (least, made)
    };
    let ((least, made), (least_without, without)) = (of(5), of(0));
    assert!(least < 0.5 * least_without, "{least} {least_without}");
    for (made, truth) in made.iter().zip([1.4, 0.8]) {
        assert_eq!(made.time.alone().drift, 0.4);
        let Dial::One { dial } = made.dial else {
            panic!("{made:?}");
        };
        assert!((dial - truth).abs() < 0.21, "{made:?}");
    }
    let dials = without.map(|made| made.dial);
    let [Dial::One { dial: fall }, Dial::One { dial: rise }] = dials else {
        panic!("{dials:?}");
    };
    assert!(rise < 0.6 && fall > 1.5, "{fall} {rise}");
}

#[test]
fn where_the_truth_is_m_the_made_rule_passes_and_k_fails_every_mark() {
    let measured = whole(Truth::Moves).measured(&setting(4));
    assert_eq!(failed(&measured.kept.marks), [""; 0]);
    let by_k = (Scope::FreeDays, &Limits::PLAN);
    let by_k = marks(&measured.kept.errors, KEEPS, by_k, 200);
    assert_eq!(failed(&by_k), ["A1", "A2", "A3"]);
}

#[test]
fn a_search_whose_best_dial_lies_at_its_edge_is_widened_until_it_lies_inside() {
    let narrow = Setting {
        numbers: Numbers {
            nodes: vec![0.0, 0.2, 0.4, 0.6],
            ..setting(4).numbers
        },
        ..setting(4)
    };
    let measured = whole(TRUE).measured(&narrow);
    let last = measured.kept.numbers.nodes.last().unwrap();
    assert!(*last > 1.4, "{last}");
    let first = measured.kept.numbers.nodes[0];
    assert!(first < 0.0, "{first}");
}

#[test]
fn a_best_dial_between_coarse_values_is_searched_again_between_them() {
    let coarse = Setting {
        numbers: Numbers {
            nodes: vec![-1.0, 0.0, 1.0, 2.0, 3.0],
            finest: 0.1,
            ..setting(4).numbers
        },
        ..setting(4)
    };
    let measured = whole(TRUE).measured(&coarse);
    let between = |low: f64, high: f64| {
        let nodes = measured.kept.numbers.nodes.iter();
        nodes.filter(|node| **node > low && **node < high).count()
    };
    assert_eq!((between(0.0, 1.0), between(1.0, 2.0)), (9, 9));
    let key = Key {
        after: After::Sixty,
        group: Group::OneLeft,
        way: Way::Fall,
    };
    let one = Form {
        shape: Shape::Height,
        kind: Kind::One,
    };
    let made = measured.kept.years[2].at(one, key).unwrap();
    let Dial::One { dial } = made.dial else {
        panic!("{made:?}");
    };
    assert!((dial - 1.4).abs() < 0.16 && dial != 1.0 && dial != 2.0);
}

pub(super) fn chosen_from(measured: &Measured) -> ChosenRule {
    let form = measured.kept.choice.as_ref().unwrap().form;
    ChosenRule {
        version: FIRST_VERSION,
        made_on: "NIFTY".to_string(),
        form,
        commit: String::new(),
        code_version: String::new(),
        marks_sha256: Limits::PLAN.sha256(),
        marks_passed: true,
        inputs: inputs(),
        bends_sha256: None,
        years: ChosenRule::dials_of(form, &measured.kept.years),
    }
}

#[test]
fn an_exam_judges_the_chosen_rule_alone_on_the_days_it_is_given() {
    let measured = true_market();
    let mut rule = chosen_from(measured);
    let form = rule.form;
    let whole = whole(TRUE);
    let exam = |rule: &ChosenRule| {
        examine(
            &whole.days[24..48],
            (rule, Some(Scope::Year2024)),
            &setting(3),
            |day: &FreeDay| whole.read(day),
        )
    };
    let examined = exam(&rule);
    assert_eq!(examined.errors.len(), 24);
    assert_eq!(failed(&examined.marks), Vec::<&str>::new());
    let own = SIMPLE + form.at();
    for (day, before) in examined.errors.iter().zip(&measured.kept.errors) {
        assert_eq!(day.date, before.date);
        for (row, held) in day.rows.iter().zip(&before.rows) {
            assert_eq!(
                row.errors,
                [held.errors[0], held.errors[1], held.errors[own]]
            );
        }
    }
    rule.years.retain(|held| held.year != 2020);
    let none = exam(&rule);
    assert!(none.errors.is_empty());
    assert_eq!(none.left_out[0].1, "no_rule_for_its_year");
}

#[test]
fn both_versions_are_measured_and_the_switch_says_only_which_of_them_is_kept() {
    let measured = true_market();
    let other = whole(TRUE).measured(&Setting {
        dials: DialsOf::EachYearsMemory,
        ..setting(3)
    });
    assert_eq!(measured.kept.dials, DialsOf::EveryDayAlike);
    assert_eq!(other.kept, measured.beside);
    assert_eq!(other.beside, measured.kept);
    assert_eq!(other.remembering, measured.remembering);
    assert_eq!(failed(&measured.beside.marks), Vec::<&str>::new());
    let years: Vec<i32> = measured
        .remembering
        .memories
        .iter()
        .map(|m| m.year)
        .collect();
    assert_eq!((years.len(), years[0], years[26]), (27, 2020, 2022));
    let of = |year| {
        let held = measured.remembering.memories.iter();
        let held = held.filter(move |held| held.year == year);
        held.map(|held| (held.days_scored, held.memory))
            .collect::<Vec<(usize, Memory)>>()
    };
    assert_eq!(of(2020), [(0, Memory::AllAlike); 9]);
    assert!(of(2021).iter().all(|(days, _)| *days == 24));
    assert!(of(2022).iter().all(|(days, _)| *days == 48));
    let first_year = |version: &Version| version.years[0].clone();
    assert_eq!(first_year(&measured.kept), first_year(&measured.beside));
    let gained = &measured.remembering.gained;
    assert_eq!((gained[0].year, gained[0].days), (None, 48));
    let shown = measured.remembering.shown.iter();
    assert!(shown.clone().all(|row| [2020, 2021].contains(&row.year)));
    assert!(shown.clone().all(|row| row.by_the_month[0] > 0.0));
}
