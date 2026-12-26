use super::*;
use crate::whatif::days::FreeDay;
use crate::whatif::form::{After, Group};
use crate::whatif::made::{Market, Truth};
use crate::whatif::make::tests::years;
use crate::whatif::measure::tests::{TRUE, Whole, setting, true_market, whole_of};
use crate::whatif::measure::{Measured, measure};
use crate::whatif::rules::Dials;
use std::sync::OnceLock;

struct Same;

impl Dialled for Same {
    fn shape(&self) -> Shape {
        Shape::Height
    }

    fn alone(&self, _: Key) -> Option<Alone> {
        Some(Alone {
            drift: 0.2,
            ..Alone::NOTHING
        })
    }

    fn dial(&self, _: Key) -> Option<Dial> {
        Some(Dial::One { dial: 1.0 })
    }
}

#[test]
fn a_step_is_whole_from_an_hour_on_and_grows_in_a_straight_line_below() {
    let step = [0.6, 1.2, -2.4];
    let follows = Followed { rule: &Same, step };
    for (minutes, share) in [(1.0, 1.0 / 60.0), (15.0, 0.25), (60.0, 1.0), (300.0, 1.0)] {
        for (way, answer) in [(Way::Fall, 1.2), (Way::Rise, -2.4)] {
            let key = Key {
                after: After::Close,
                group: Group::OneLeft,
                way,
            };
            let Some(Rule::Height(found)) = follows.rule(key, minutes, 13.0, 0.5) else {
                panic!("the rule keeps its shape");
            };
            let told = Dials {
                alone: Alone {
                    drift: 0.2 + share * 0.6,
                    ..Alone::NOTHING
                },
                answer: 1.0 + share * answer,
            };
            assert!((found.answer - told.answer).abs() < 1e-12, "{found:?}");
            assert!((found.alone.drift - told.alone.drift).abs() < 1e-12);
            assert_eq!((found.alone.time, found.alone.bend), (0.0, None));
        }
    }
    let none = Followed {
        rule: &Same,
        step: Step::default(),
    };
    let key = Key::all().next().unwrap();
    assert_eq!(
        none.rule(key, 5.0, 13.0, 0.5),
        Same.rule(key, 5.0, 13.0, 0.5)
    );
}

const OTHER: Truth = Truth::Height {
    fall: 3.4,
    rise: 2.8,
};
const TURNS: usize = 36;

struct Turned {
    before: Whole,
    after: Whole,
    measured: Measured,
}

impl Turned {
    fn read(&self, day: &FreeDay) -> Read {
        match day.day().date < self.before.held.market.dates[TURNS] {
            true => self.before.read(day),
            false => self.after.read(day),
        }
    }

    fn followed(&self, threads: usize) -> ThatFollow {
        let read = |day: &FreeDay| self.read(day);
        let (trading, days) = (&self.before.held.trading, &self.before.days);
        that_follow(&self.measured.kept, trading, days, &setting(threads), read)
    }
}

fn turned() -> &'static Turned {
    static TURNED: OnceLock<Turned> = OnceLock::new();
    TURNED.get_or_init(|| {
        let of = |truth| {
            whole_of(Market {
                tilt_swing: 0.6,
                ..Market::of(truth, years())
            })
        };
        let turned = Turned {
            before: of(TRUE),
            after: of(OTHER),
            measured: true_market().clone(),
        };
        let read = |day: &FreeDay| turned.read(day);
        let (trading, days) = (&turned.before.held.trading, &turned.before.days);
        let measured = measure(trading, days, &setting(4), read);
        Turned { measured, ..turned }
    })
}

#[test]
fn a_market_whose_answers_changed_is_followed_and_missed_by_less() {
    let turned = turned();
    let found = turned.followed(4);
    assert_eq!(found, turned.followed(1));
    let years: Vec<(i32, usize)> = found
        .years
        .iter()
        .map(|year| (year.year, year.steps.len()))
        .collect();
    assert_eq!(years, [(2020, 24), (2021, 24), (2022, 0)]);
    let (all, by_year) = found.beside.split_first().unwrap();
    assert_eq!((all.year, all.days), (None, 48));
    let of = |year: i32| by_year.iter().find(|row| row.year == Some(year)).unwrap();
    assert!(of(2021).following < 0.4 * of(2021).standing, "{by_year:?}");
    let standing: f64 = by_year.iter().map(|year| year.standing).sum();
    assert!((standing - all.standing).abs() < 1e-9);
    assert_eq!(all.less_by_1_in_100_in_redraws, Some(1.0));
    assert_eq!(found.left_out, Vec::new());
    let last = found.years[1].steps.values().last().unwrap().1;
    assert!(last[1] > 0.8 && last[2] > 0.8, "{last:?}");
    let days: Vec<Date> = found.errors.iter().map(|day| day.date).collect();
    let kept = turned.measured.kept.errors.iter().map(|day| day.date);
    assert_eq!(days, kept.collect::<Vec<Date>>());
    let marks = |marks: &[Mark]| marks.iter().map(|mark| mark.name).collect::<Vec<_>>();
    assert_eq!(marks(&found.marks), marks(&turned.measured.kept.marks));
}

#[test]
fn a_market_that_stays_as_it_was_keeps_its_rule() {
    let measured = true_market();
    let whole = whole_of(Market {
        tilt_swing: 0.6,
        ..Market::of(TRUE, years())
    });
    let read = |day: &FreeDay| whole.read(day);
    let trading = &whole.held.trading;
    let found = that_follow(&measured.kept, trading, &whole.days, &setting(4), read);
    let all = &found.beside[0];
    assert!((all.following / all.standing - 1.0).abs() < 0.05, "{all:?}");
    assert!(!found.may_take_its_place(), "{all:?}");
    let told = that_follow_json(&found, &[]);
    assert_eq!(told["may_take_the_rule_s_place"], json!(false));
    let rows = |name: &str| told[name].as_array().unwrap().clone();
    assert_eq!(rows("beside_the_rule").len(), 3);
    assert_eq!(
        rows("beside_the_rule")[0]["that_follows"],
        json!(all.following)
    );
    assert_eq!(rows("years").len(), 3);
    let steps = &rows("years")[0]["steps"];
    assert_eq!(steps[1]["days_left"], json!("1"));
    assert_eq!(
        (&steps[1]["days"], &steps[2]["days"]),
        (&json!(12), &json!(0))
    );
    assert_eq!(
        steps[2]["drift"],
        json!({ "middle": null, "largest": null })
    );
    let largest = found.years[0].steps.values().filter(|(kind, _)| *kind == 1);
    let largest = largest.map(|(_, step)| step[2].abs()).reduce(f64::max);
    assert_eq!(steps[1]["answer_to_a_rise"]["largest"], json!(largest));
    assert_eq!(
        told["marks"]["each"].as_array().unwrap().len(),
        found.marks.len()
    );
}

fn that_would(passed: &[bool], less: Option<f64>) -> bool {
    let whole = true_market().kept.marks.first().unwrap();
    let marks = passed.iter().map(|passed| Mark {
        passed: *passed,
        ..whole.clone()
    });
    let found = ThatFollow {
        years: Vec::new(),
        errors: Vec::new(),
        marks: marks.collect(),
        beside: vec![Beside {
            year: None,
            days: 48,
            standing: 2.0,
            following: 1.0,
            less_in_redraws: Some(1.0),
            less_by_1_in_100_in_redraws: less,
        }],
        left_out: Vec::new(),
    };
    found.may_take_its_place()
}

#[test]
fn it_takes_the_rule_s_place_only_with_every_mark_and_one_in_a_hundred_less_in_95_redraws() {
    assert!(that_would(&[true, true], Some(0.95)));
    assert!(!that_would(&[true, false], Some(1.0)));
    assert!(!that_would(&[], Some(1.0)));
    assert!(!that_would(&[true, true], Some(0.949)));
    assert!(!that_would(&[true, true], None));
}

#[test]
fn one_in_a_hundred_less_is_asked_of_every_redraw_and_not_only_of_the_sum() {
    let turned = turned();
    let kept = &turned.measured.kept;
    let choice = kept.choice.as_ref().unwrap().form;
    let column = SIMPLE + choice.at();
    let times = |times: f64| -> Vec<DayErrors> {
        let mut days = kept.errors.clone();
        for day in &mut days {
            *day = day.of_rules(&[0, 1, column]);
            for row in &mut day.rows {
                row.errors[SIMPLE] *= times;
            }
        }
        days
    };
    let share = |of: f64| {
        let all = beside(kept, &times(of), 200).remove(0);
        (
            all.less_in_redraws.unwrap(),
            all.less_by_1_in_100_in_redraws.unwrap(),
        )
    };
    assert_eq!(share(0.995), (1.0, 0.0));
    assert_eq!(share(0.985), (1.0, 1.0));
    assert_eq!(share(1.001), (0.0, 0.0));
    let half = &times(0.985)[24..];
    let rows = beside(kept, half, 200);
    assert_eq!(
        rows.iter().map(|row| row.days).collect::<Vec<_>>(),
        [24, 24]
    );
}
