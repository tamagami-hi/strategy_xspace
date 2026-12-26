use super::*;

fn asked(range: Option<[f64; 2]>) -> Check {
    Check {
        after: After::Close,
        on: "all_days",
        way: "fall",
        what: "",
        found: None,
        range,
        needed: 0.1,
        days: 3,
        judges: true,
        passed: false,
    }
}

#[test]
fn a_check_passes_at_its_limit_and_an_unknown_number_never_passes() {
    let most = |found| asked(None).at_most("worse_by", found);
    assert!(most(Some(0.1)).passed && most(Some(-5.0)).passed);
    assert!(!most(Some(0.11)).passed && !most(None).passed);
    let within = |found| asked(None).within("off_by", found);
    assert!(within(Some(0.1)).passed && within(Some(-0.1)).passed);
    assert!(!within(Some(0.11)).passed && !within(Some(-0.11)).passed && !within(None).passed);
    let found = within(Some(0.4));
    assert_eq!(
        (found.what, found.found, found.needed),
        ("off_by", Some(0.4), 0.1)
    );
    assert_eq!((found.on, found.way, found.days), ("all_days", "fall", 3));
}

#[test]
fn a_range_fails_only_when_the_whole_of_it_lies_beyond_the_limit() {
    let reaches = |low, high| {
        let check = asked(Some([low, high])).range_reaches("range", Some(0.3));
        check.passed
    };
    assert!(reaches(-0.05, 0.05) && reaches(0.1, 0.5) && reaches(-0.5, -0.1));
    assert!(reaches(-0.5, 0.5));
    assert!(!reaches(0.11, 0.5) && !reaches(-0.5, -0.11));
    assert!(!asked(None).range_reaches("range", Some(0.0)).passed);
    assert!(!asked(Some([0.0, 0.0])).range_reaches("range", None).passed);
}
