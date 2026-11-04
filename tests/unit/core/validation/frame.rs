use super::*;

#[test]
fn each_error_of_cscv_reads_as_itself() {
    let split = |error: SplitError| reason_of(CscvError::Split(error));
    assert_eq!(split(SplitError::OddGroups(3)), Unknown::GroupsNotEven);
    let uneven = SplitError::UnevenSplit {
        groups: 0,
        test_groups: 0,
    };
    assert_eq!(split(uneven), Unknown::GroupsNotEven);
    let above = SplitError::GroupsAboveDays {
        groups: 16,
        days: 7,
    };
    assert_eq!(split(above), Unknown::GroupsAboveSessions);
    let many = SplitError::TooManySplits { found: 9, limit: 1 };
    assert_eq!(split(many), Unknown::TooManySplits);
    assert_eq!(reason_of(CscvError::Ragged), Unknown::RaggedSeries);
    assert_eq!(reason_of(CscvError::ShortHalf), Unknown::TooFewSessions);
    assert_eq!(reason_of(CscvError::ConstantHalf), Unknown::ConstantSeries);
    assert_eq!(reason_of(CscvError::TooFewTrials), Unknown::TooFewTrials);
    assert_eq!(reason_of(CscvError::Stopped), Unknown::Stopped);
}

#[test]
fn a_p_value_that_is_no_probability_reads_as_that() {
    assert_eq!(corrections(&[0.1, f64::NAN]).err(), Some(Unknown::NoPValue));
    assert!(corrections(&[0.1, 0.2]).is_ok());
}
