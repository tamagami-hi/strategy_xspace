use super::*;
use crate::whatif::growth::tests::growth;
use serde_json::{Value, json};

pub(crate) fn given(years: &[(i32, f64)]) -> Bends {
    Bends::parse(&report(years)).unwrap()
}

pub(crate) fn grown_by(years: &[i32], grows: [Growth; NEAR.len()]) -> Bends {
    let rows = years.iter().map(|year| row(*year, grows));
    let report = json!({"by_the_mean": rows.collect::<Vec<Value>>()});
    Bends::parse(&serde_json::to_vec(&report).unwrap()).unwrap()
}

fn row(year: i32, [today, one]: [Growth; NEAR.len()]) -> Value {
    let level = [today.level, one.level];
    let usual = json!({"places": PLACES, "gain": today.gain, "level": level});
    json!({"year": year, "number": 0.4, "days": 90, "usual": usual})
}

fn report(years: &[(i32, f64)]) -> Vec<u8> {
    let rows = years.iter();
    let mut rows: Vec<Value> = rows
        .map(|(year, times)| row(*year, [growth(*times); 2]))
        .collect();
    rows.push(json!({"year": 2019, "number": 0.9, "usual": null}));
    let report = json!({
        "asked": {"answer": "not_known"},
        "by_the_mean": rows,
        "years": [{"year": 2023, "number": -0.7}],
    });
    serde_json::to_vec(&report).unwrap()
}

fn grows(times: f64) -> Grows {
    Grows::of(growth(times))
}

#[test]
fn each_year_has_its_growth_for_0_and_1_day_left_alone() {
    let bends = given(&[(2023, 0.35), (2025, -0.1), (2026, 0.35)]);
    assert!(bends.are_given());
    for group in Group::ALL {
        let expected = group.is_marked().then(|| grows(0.35));
        assert_eq!(bends.of(2023, group), expected, "{}", group.name());
    }
    assert_eq!(bends.of(2025, Group::OneLeft), Some(grows(-0.1)));
    assert_eq!(bends.of(2024, Group::OneLeft), None);
    assert_eq!(bends.of(2019, Group::OneLeft), None, "nothing usual");
    let tried = bends.tried(Group::ExpiryDay);
    assert_eq!(tried, BTreeSet::from([grows(-0.1), grows(0.35)]));
    assert!(bends.tried(Group::More).is_empty());
    assert_eq!(bends.growth(2025, 1), Some(grows(-0.1).growth()));
    assert_eq!((bends.growth(2025, 2), bends.growth(2024, 0)), (None, None));
}

#[test]
fn a_day_before_the_expiry_has_a_usual_smile_of_its_own() {
    let one = Growth {
        level: [0.01; PLACES.len()],
        ..growth(0.3)
    };
    let bends = grown_by(&[2023], [growth(0.3), one]);
    for group in [Group::LastHour, Group::ExpiryDay] {
        assert_eq!(bends.of(2023, group), Some(grows(0.3)));
    }
    assert_eq!(bends.of(2023, Group::OneLeft), Some(Grows::of(one)));
}

#[test]
fn a_report_without_a_usual_smile_or_with_one_at_other_places_is_refused() {
    let refused = |report: &Value| {
        let bytes = serde_json::to_vec(report).unwrap();
        Bends::parse(&bytes).unwrap_err()
    };
    let old = json!({"asked": {"answer": "judged"}, "years": [{"year": 2023, "number": 0.4}]});
    assert!(refused(&old).contains("no usual smile"));
    let none = json!({"by_the_mean": [{"year": 2023, "number": 0.4, "usual": null}]});
    assert!(refused(&none).contains("no year with a usual smile"));
    let mut other = json!({"by_the_mean": [row(2023, [growth(1.0); 2])]});
    other["by_the_mean"][0]["usual"]["places"][0] = json!(-5.0);
    assert!(refused(&other).contains("other places"));
}

#[test]
fn the_report_s_own_checksum_goes_along_and_without_a_report_there_is_none() {
    let bytes = report(&[(2023, 0.3)]);
    let bends = Bends::parse(&bytes).unwrap();
    assert_eq!(bends.sha256(), Some(&sha256_hex(&bytes)[..]));
    assert_eq!((NO_BENDS.sha256(), NO_BENDS.are_given()), (None, false));
    assert_eq!(NO_BENDS.of(2023, Group::OneLeft), None);
}
