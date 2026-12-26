use super::*;
use crate::whatif::bends_in_time::tests::helped;
use crate::whatif::days::Index;
use crate::whatif::laid::tests::{REDRAWS, laid_days};
use time::Duration;

const ONE_BETTER: [f64; 2] = [1.0, 0.8];

fn moved(days: Vec<LaidDay>, by: i64) -> Vec<LaidDay> {
    let by = Duration::days(by);
    let moved = days.into_iter().map(|mut held| {
        held.day.date += by;
        held.day.expiry += by;
        held.in_time.date += by;
        held.beside.date += by;
        held.errors.date += by;
        held
    });
    moved.collect()
}

fn told_of(on: LaidOn, days: &[LaidDay]) -> Value {
    let told = told(on, days, &Limits::PLAN, REDRAWS);
    assert_eq!(told.said["answer"], told.report["answer"]);
    assert_eq!(told.said["conditions"], told.report["conditions"]);
    told.report
}

fn names(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(held) => {
            for (name, value) in held {
                found.insert(name.clone());
                names(value, found);
            }
        }
        Value::Array(held) => held.iter().for_each(|value| names(value, found)),
        _ => (),
    }
}

#[test]
fn a_day_outside_the_judged_ones_changes_no_answer_and_bears_no_word_of_judgement() {
    let judging = laid_days(&helped, ONE_BETTER);
    let wrong = |_, _, _| [0.0, 3.0];
    let before = moved(laid_days(&wrong, [1.0, 9.0]), -366);
    let after = moved(laid_days(&wrong, [1.0, 9.0]), 731);
    assert!(
        before
            .iter()
            .all(|held| held.day.date < judging[0].day.date)
    );
    let every = [before, judging.clone(), after].concat();
    let (alone, among) = (
        told_of(LaidOn::Finnifty, &judging),
        told_of(LaidOn::Finnifty, &every),
    );
    assert_eq!(alone["answer"], "passed");
    assert_eq!(among["answer"], alone["answer"]);
    assert_eq!(among["conditions"], alone["conditions"]);
    assert_eq!(among["judged"], alone["judged"]);
    assert_eq!(alone["shown"]["before_it_judges"], Value::Null);
    let shown = &among["shown"];
    for (block, first) in [
        ("before_it_judges", "2021-12-31"),
        ("after_it_judged", "2025-01-01"),
    ] {
        assert_eq!(shown[block]["days"]["first"], first);
        assert_eq!(shown[block]["days"]["expiry_days"], 40);
        let rows = shown[block]["single_predictions"]["rows"].as_array();
        assert!(!rows.unwrap().is_empty());
    }
    let (mut of_shown, mut of_judged) = (BTreeSet::new(), BTreeSet::new());
    names(shown, &mut of_shown);
    names(&among["judged"], &mut of_judged);
    for word in WORDS_OF_JUDGEMENT {
        assert!(of_judged.contains(word), "{word}");
        assert!(!of_shown.contains(word), "{word}");
    }
    let text = shown.to_string();
    for word in ["\"trusted\"", "\"failed\"", "\"passed\"", "\"not_known\""] {
        assert!(!text.contains(word), "{word}");
    }
    assert!(!of_judged.contains("looks"));
}

#[test]
fn a_day_whose_expiry_nifty_has_too_is_counted_once_and_its_own_ones_are_shown_again_apart() {
    let mut days = laid_days(&helped, ONE_BETTER);
    let without = told_of(LaidOn::Banknifty, &days);
    for (at, held) in days.iter_mut().enumerate() {
        held.nifty_expires = match at {
            0..60 => Some(held.day.expiry),
            60..70 => Some(held.day.expiry + Duration::days(1)),
            _ => None,
        };
    }
    let told = told_of(LaidOn::Banknifty, &days);
    let counts = &told["judged"]["days"];
    let count = |of: &Value, name: &str| of[name].as_u64().unwrap();
    assert_eq!(
        (count(counts, "expiry_days"), count(counts, "days_before")),
        (40, 40)
    );
    assert_eq!(count(counts, "nifty_has_their_expiry"), 60);
    assert_eq!(count(counts, "with_an_expiry_of_their_own"), 10);
    assert_eq!(count(counts, "not_known_whether_nifty_has_it"), 10);
    let options = |block: &Value| {
        let rows = &block["single_predictions"]["rows"];
        rows[0]["options"].as_u64().unwrap()
    };
    assert_eq!(options(&told["judged"]), 80);
    let own = &told["shown"]["with_an_expiry_of_its_own"];
    assert_eq!(options(own), 10);
    assert_eq!(count(&own["days"], "with_an_expiry_of_their_own"), 10);
    assert_eq!(told["answer"], without["answer"]);
    assert_eq!(told["conditions"], without["conditions"]);
    for part in ["single_predictions", "what_time_alone_takes"] {
        assert_eq!(told["judged"][part], without["judged"][part], "{part}");
    }
}

#[test]
fn the_words_are_the_index_s_own() {
    let better = laid_days(&helped, ONE_BETTER);
    let worse = laid_days(&helped, [1.0, 1.2]);
    let word = |on, days: &[LaidDay]| told_of(on, days)["answer"].clone();
    assert_eq!(word(LaidOn::Banknifty, &better), "not_stopped");
    assert_eq!(word(LaidOn::Banknifty, &worse), "stopped");
    assert_eq!(word(LaidOn::Finnifty, &better), "passed");
    assert_eq!(word(LaidOn::Finnifty, &worse), "failed");
    assert_eq!(word(LaidOn::Finnifty, &[]), "not_read");
    let told = told_of(LaidOn::Finnifty, &worse);
    assert_eq!(told["conditions"]["single_predictions"], "failed");
    assert_eq!(told["conditions"]["time_alone"], "passed");
    assert_eq!(told["judged_between"], json!(["2022-10-19", "2023-12-31"]));
}

#[test]
fn days_and_weeks_are_counted_by_the_kind_of_day_and_the_year_before_any_figure() {
    let day = |date: Date, left: i64| {
        let of = Day {
            date,
            expiry: date + Duration::days(left),
            days_left: left as usize,
        };
        (of, Some(of.expiry))
    };
    let days = [
        day(time::macros::date!(2022 - 10 - 17), 1),
        day(time::macros::date!(2022 - 10 - 18), 0),
        day(time::macros::date!(2022 - 10 - 24), 1),
        day(time::macros::date!(2022 - 10 - 25), 0),
        day(time::macros::date!(2023 - 01 - 03), 0),
        day(time::macros::date!(2025 - 01 - 28), 0),
    ];
    let told = counted(LaidOn::Finnifty, &days);
    let of = |when: &str| {
        let told = &told[when];
        ["expiry_days", "days_before", "weeks"].map(|name| told[name].as_u64().unwrap())
    };
    assert_eq!(of("shown_before"), [1, 1, 1]);
    assert_eq!(of("judging"), [2, 1, 2]);
    assert_eq!(of("shown_after"), [1, 0, 1]);
    let years = &told["judging"]["years"];
    assert_eq!(years["2022"], json!({"expiry_days": 1, "days_before": 1}));
    assert_eq!(years["2023"], json!({"expiry_days": 1, "days_before": 0}));
    assert_eq!(told["judged_between"][0], "2022-10-19");
    assert_eq!(told["judging"]["first"], "2022-10-24");
}

#[test]
fn a_line_a_day_and_place_says_whether_it_is_among_the_judged_days() {
    let mut days = laid_days(&helped, ONE_BETTER)[..1].to_vec();
    days[0].nifty_expires = Some(time::macros::date!(2023 - 01 - 05));
    let days = [moved(days.clone(), -366), days].concat();
    let text = laid_csv(LaidOn::Finnifty, &days);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[1],
        "2021-12-31,2021-12-31,0,2023-01-05,false,near,put,60,1,1.000000,1.000000"
    );
    assert_eq!(
        lines[4],
        "2023-01-01,2023-01-01,0,2023-01-05,true,further_out,put,60,1,1.000000,0.800000"
    );
    assert_eq!(lines.len(), 5);
    assert_eq!(LaidOn::Finnifty.index(), Index::Finnifty);
}
