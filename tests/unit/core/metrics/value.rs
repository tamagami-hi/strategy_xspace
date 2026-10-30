use super::*;
use time::macros::date;

#[test]
fn a_whole_value_is_written_as_an_integer_and_a_real_one_as_a_fraction() {
    let paise = serde_json::to_string(&Metric::paise(Some(20_000), 6)).unwrap();
    assert_eq!(paise, r#"{"value":20000,"n":6,"unit":"paise"}"#);
    let ratio = serde_json::to_string(&Metric::ratio(4, 6)).unwrap();
    assert!(
        ratio.starts_with(r#"{"value":0.6666666666666666,"n":6,"#),
        "{ratio}"
    );
    let unknown = serde_json::to_string(&Metric::paise(None, 3)).unwrap();
    assert_eq!(unknown, r#"{"value":null,"n":3,"unit":"paise"}"#);
}

#[test]
fn a_day_metric_carries_its_date_and_an_episode_its_three_dates() {
    let mut best = Metric::paise(Some(46_750), 6);
    best.date = Some(date!(2026 - 08 - 03));
    let text = serde_json::to_string(&best).unwrap();
    assert!(text.ends_with(r#""date":"2026-08-03"}"#), "{text}");
    let mut deepest = Metric::paise(Some(83_500), 6);
    deepest.episode = Some(Episode {
        start: None,
        trough: date!(2026 - 08 - 04),
        recovery: None,
    });
    let text = serde_json::to_string(&deepest).unwrap();
    assert!(
        text.ends_with(r#""episode":{"start":null,"trough":"2026-08-04","recovery":null}}"#),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<Metric>(&text).unwrap(), deepest);
}

#[test]
fn a_ratio_of_nothing_is_unknown_and_a_sum_with_an_unknown_part_is_unknown() {
    assert_eq!(Metric::ratio(0, 0).value, None);
    assert_eq!(Metric::ratio(0, 0).n, 0);
    assert_eq!(sum([Some(1), Some(2)]), Some(3));
    assert_eq!(sum([Some(1), None]), None);
    assert_eq!(sum([Some(i64::MAX), Some(1)]), None);
    assert_eq!(nano_to_paise(1_500_000_000), 1.5);
}
