use super::*;
use crate::whatif::alone::Step;
use crate::whatif::bends_made::Answer;
use serde_json::{Value, json};

pub(crate) fn given(years: &[(i32, f64)]) -> Bends {
    Bends::parse(&report("judged", years)).unwrap()
}

fn report(answer: &str, years: &[(i32, f64)]) -> Vec<u8> {
    let mut rows: Vec<Value> = years
        .iter()
        .map(|(year, number)| json!({"year": year, "number": number, "rows": []}))
        .collect();
    rows.push(json!({"year": 2019, "number": null}));
    serde_json::to_vec(&json!({"asked": {"answer": answer}, "years": rows})).unwrap()
}

#[test]
fn each_year_has_its_number_in_hundredths_for_0_and_1_day_left_alone() {
    let bends = given(&[(2023, 0.35), (2025, -0.1), (2026, 0.35)]);
    assert!(bends.are_given());
    for group in Group::ALL {
        let expected = group.is_marked().then_some(35);
        assert_eq!(bends.of(2023, group), expected, "{}", group.name());
    }
    assert_eq!(bends.of(2025, Group::OneLeft), Some(-10));
    assert_eq!(bends.of(2024, Group::OneLeft), None);
    assert_eq!(bends.of(2019, Group::OneLeft), None);
    assert_eq!(bends.tried().collect::<Vec<i32>>(), [-10, 35]);
}

#[test]
fn a_number_is_taken_only_from_a_report_whose_answer_is_judged() {
    for answer in [Answer::Dropped, Answer::NotKnown] {
        let refused = Bends::parse(&report(answer.name(), &[(2023, 0.1)])).unwrap_err();
        assert!(refused.contains(answer.name()), "{refused}");
    }
    let refused = Bends::parse(b"{}").unwrap_err();
    assert!(refused.contains("no number"), "{refused}");
}

#[test]
fn the_report_s_own_checksum_goes_along_and_without_a_report_there_is_none() {
    let bytes = report("judged", &[(2023, 0.3)]);
    let bends = Bends::parse(&bytes).unwrap();
    assert_eq!(bends.sha256(), Some(&sha256_hex(&bytes)[..]));
    assert_eq!((NO_BENDS.sha256(), NO_BENDS.are_given()), (None, false));
    assert_eq!(NO_BENDS.of(2023, Group::OneLeft), None);
}

#[test]
fn a_number_from_the_finer_steps_is_read_as_it_was_written() {
    let bends = given(&[(2023, 0.37), (2025, 0.29)]);
    let of = |year| bends.of(year, Group::OneLeft);
    assert_eq!((of(2023), of(2025)), (Some(37), Some(29)));
    let step = |bend| Step {
        time: 0,
        drift: 0,
        bend,
    };
    assert_eq!(step(of(2025)).alone().bend, Some(0.29));
}
